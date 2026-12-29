# AgentFirewall

**Proxy de seguridad y auditoría open-core para agentes de IA y herramientas/servidores MCP.**
Intercepta cada invocación antes de su ejecución, aplica políticas deterministas con aislamiento multi-tenant (`ALLOW`, `DENY`, `REQUIRE_APPROVAL`) y registra un rastro completo en PostgreSQL.
Construido en **Rust (`Axum` + `Tokio` + `SQLx`)** para el Data Plane y **React + TypeScript + Tailwind** para el Control Plane SaaS.

---

## Qué incluye el Hito 1 (MVP)

- **Data Plane (`apps/proxy-rust`):** `POST /v1/proxy/tool-call` autenticado con `X-API-Key` (hash SHA-256), aislamiento estricto por `tenant_id`, rate limiting por minuto (`rate_limit_rpm`), `GET /health` y forwarding opcional a un servidor MCP vía `UPSTREAM_MCP_URL`.
- **Motor de reglas determinista:** evaluación por prioridad, patrones glob (`*`, `?`) y guardrails integrados contra SQL destructivo (`DROP`, `DELETE FROM`, `TRUNCATE`, `UPDATE` sin `WHERE`) y acceso a archivos `.env`.
- **Flujo Human-in-the-Loop (`REQUIRE_APPROVAL`):** las llamadas sensibles se guardan como `PENDING`, se aprueban o rechazan en vivo desde el dashboard y el agente puede consultar/reintentar con `approval_request_id`.
- **Control Plane SaaS (`apps/web`):** dashboard para inspeccionar agentes registrados, gestionar reglas CRUD, revisar la línea de tiempo de `audit_logs` y aprobar/rechazar peticiones pendientes.
- **Documentación técnica viva (`docs/`):**
  - [Arquitectura y API](docs/architecture.md)
  - [ADR 0001 — Rust + Axum frente a Python](docs/adr/0001-rust-axum-proxy.md)
  - [Changelog](CHANGELOG.md)

---

## Inicio rápido (100% reproducible con Docker)

No necesitas instalar Rust ni Node.js en tu máquina local; todo se compila en contenedores multi-stage sin rutas absolutas:

```bash
git clone https://github.com/blaster-ops/agentfirewall.git
cd agentfirewall
cp .env.example .env
docker compose up --build
```

Una vez saludable:
- **Dashboard SaaS (Web):** http://localhost:3000
- **Proxy API (Data & Control Plane):** http://localhost:8080
- **Healthcheck:** http://localhost:8080/health

Para ejecutar la prueba end-to-end (verifica `/health`, rechazo `401` sin clave válida y 3 llamadas reales: `ALLOW`, `DENY` con `DROP TABLE pedidos` y `REQUIRE_APPROVAL`):

```bash
./infra/docker/simulate.sh
```

---

## Flujo de trabajo: Antigravity Remote + respaldo local

1. **Desarrollo principal en Antigravity Remote:** edición, compilación (`cargo test`, `npm run build`), ejecución Docker y Pull Requests corren en la VM remota vinculada a este repositorio — sin desfases entre PC de escritorio y laptop.
2. **Respaldo local en cualquier PC:** clona el repo, copia `.env.example` a `.env` y levanta con `docker compose up --build`. Las migraciones SQL (`apps/proxy-rust/migrations/`) y el seed demo (`infra/docker/seed.sql`) son idempotentes y se aplican automáticamente al arrancar cuando `SEED_DEMO_DATA=true`.
3. **Estrategia de ramas:** `main` se mantiene estable; cada incremento parte en una rama de feature (ej. `feat/hito-1-base`) y se integra vía Pull Request usando `.github/PULL_REQUEST_TEMPLATE.md`.

---

## Seguridad desde el diseño

- **Sin API keys en texto plano:** `infra/docker/seed.sql` únicamente inserta el digest SHA-256 de la clave demo.
- **Prepared statements:** todas las consultas en `sqlx` son parametrizadas y con scoping obligatorio por `tenant_id`.
- **Logs sin secretos:** `tracing` y los structs de configuración redactan tokens, claves API y cadenas de conexión.
- **Fail-closed:** si ninguna política coincide, el proxy deniega la llamada por defecto.

> Nota de desarrollo: las credenciales de `.env.example` son exclusivas para entorno local de demostración. Cámbialas antes de exponer el servicio fuera de tu red local.

---

## Licencia

Distribuido bajo licencia **Apache-2.0** para el núcleo open-core. Consulta [LICENSE](LICENSE) para más detalles.
