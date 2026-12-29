# Arquitectura de AgentFirewall (Hito 1 — MVP)

AgentFirewall separa claramente el **Data Plane** (proxy de baja latencia que intercepta llamadas de agentes) del **Control Plane** (panel web SaaS y API administrativa para políticas, auditoría y aprobaciones humanas).

## Diagrama de flujo

```mermaid
flowchart LR
    Agent["Agente IA / Cliente MCP"] -->|"POST /v1/proxy/tool-call (X-API-Key)"| Auth["Middleware Auth SHA-256 + tenant_id"]
    Auth --> RL["Rate Limiter por agente (RPM)"]
    RL --> Engine["Motor de Políticas + Guardrails SQL/.env"]
    Engine -->|"ALLOW"| Upstream["Upstream MCP (opcional) o Dry-Run"]
    Engine -->|"DENY"| Audit["audit_logs (PostgreSQL)"]
    Engine -->|"REQUIRE_APPROVAL"| Queue["approval_requests PENDING"]
    Upstream --> Audit
    Queue --> Audit
    Admin["Dashboard React (apps/web)"] -->|"GET/POST /v1/admin/* (X-Admin-Token + X-Tenant-Id)"| AdminAPI["Control Plane API (Axum)"]
    AdminAPI <--> DB["PostgreSQL Multi-Tenant"]
    Audit --> DB
    Queue --> DB
```

## Principios de aislamiento multi-tenant

1. **Autenticación del Data Plane (`X-API-Key`):** la clave enviada por el agente se transforma con SHA-256 en memoria y se compara contra `api_keys.key_hash` usando *prepared statements* (`sqlx::query`). Nunca se almacena en texto plano ni se escribe en logs.
2. **Binding estricto de `tenant_id`:** el `tenant_id` proviene siempre de la fila autenticada de `api_keys`. Si el cliente envía además `X-Tenant-Id` y no coincide, el proxy responde `403 Forbidden`.
3. **Scoping obligatorio en consultas:** políticas, auditoría y aprobaciones filtran siempre por `tenant_id` (y las aprobaciones consultadas desde el Data Plane filtran además por `agent_id`).
4. **Fail-closed:** si no existe ninguna política coincidente para la herramienta invocada, la decisión por defecto es `DENY`.
5. **Defensa en profundidad:** incluso si una política `ALLOW` coincide, el motor ejecuta guardrails deterministas sobre los argumentos para bloquear `DROP`, `DELETE FROM`, `TRUNCATE`, `UPDATE` sin `WHERE` y accesos a `.env` (salvo que una política defina explícitamente `"bypass_guardrails": true`).

## Resumen de endpoints

### Público / Salud
| Método | Ruta | Descripción |
| --- | --- | --- |
| `GET` | `/health` | Verifica disponibilidad del proxy y conectividad `SELECT 1` contra PostgreSQL. |

### Data Plane (`X-API-Key`)
| Método | Ruta | Descripción |
| --- | --- | --- |
| `POST` | `/v1/proxy/tool-call` | Evalúa una invocación de herramienta (`ALLOW`, `DENY`, `REQUIRE_APPROVAL`, `RATE_LIMITED`) y la audita. |
| `GET` | `/v1/proxy/approvals/{id}` | Permite al agente propietario consultar el estado de su solicitud de aprobación. |

### Control Plane (`X-Admin-Token` + `X-Tenant-Id` en rutas de tenant)
| Método | Ruta | Descripción |
| --- | --- | --- |
| `GET` | `/v1/admin/tenants` | Lista los tenants disponibles para el selector del dashboard (solo requiere `X-Admin-Token`). |
| `GET` | `/v1/admin/agents` | Lista los agentes (`api_keys`) del tenant sin exponer `key_hash`. |
| `GET` | `/v1/admin/policies` | Lista las políticas del tenant ordenadas por prioridad ascendente. |
| `POST` | `/v1/admin/policies` | Crea una nueva política para el tenant. |
| `PUT` | `/v1/admin/policies/{id}` | Actualiza una política perteneciente al tenant. |
| `DELETE` | `/v1/admin/policies/{id}` | Elimina una política perteneciente al tenant. |
| `GET` | `/v1/admin/audit-logs` | Devuelve hasta 100 registros recientes de auditoría (filtros `?decision=` y `?tool=`). |
| `GET` | `/v1/admin/approvals` | Lista solicitudes de aprobación (`?status=PENDING|APPROVED|REJECTED`). |
| `POST` | `/v1/admin/approvals/{id}/approve` | Aprueba atómicamente una solicitud `PENDING` del tenant. |
| `POST` | `/v1/admin/approvals/{id}/reject` | Rechaza atómicamente una solicitud `PENDING` del tenant. |

> **Nota Hito 1:** el Control Plane utiliza un token administrativo compartido por variable de entorno (`ADMIN_API_TOKEN`) con comparación en tiempo constante. La autenticación JWT / OAuth multi-usuario está planificada para el Hito 2.
