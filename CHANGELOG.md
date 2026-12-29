# Changelog

Todos los cambios relevantes de **AgentFirewall** se documentan en este archivo.
El formato sigue [Keep a Changelog](https://keepachangelog.com/es-ES/1.1.0/) y el proyecto adhiere a [Semantic Versioning](https://semver.org/lang/es/).

## [Unreleased]

### Planificado (Hito 2)
- Autenticación JWT / OAuth para el Control Plane (`apps/web`).
- Generación y rotación de API keys desde el panel web.
- Integración real con servidores MCP vía HTTP/SSE y stdio adapter.
- Reglas de rate limiting distribuidas (Redis) y métricas OpenTelemetry / Prometheus.

## [0.1.0-alpha.1] - 2026-12-29

### Añadido (Hito 1 — MVP compilable de punta a punta)
- **Monorepo e infraestructura reproducible (`Antigravity Remote` + respaldo local):** `docker-compose.yml`, `.env.example`, `.gitignore`, Dockerfiles multi-stage (`infra/docker/proxy.Dockerfile`, `infra/docker/web.Dockerfile`) y `infra/docker/nginx.conf`.
- **Modelo de datos multi-tenant (PostgreSQL):** migración `0001_init_multi_tenant.sql` con tablas `tenants`, `api_keys`, `policies`, `approval_requests`, `audit_logs`, enums `policy_action`/`approval_status` e índices por `tenant_id`.
- **Seed idempotente:** `infra/docker/seed.sql` con 1 tenant demo, 1 agente (`key_hash` SHA-256 únicamente) y 3 políticas base (`DENY`, `REQUIRE_APPROVAL`, `ALLOW`).
- **Data Plane en Rust (`apps/proxy-rust`):** `Axum` + `Tokio` + `SQLx` + `tracing` + `reqwest`, endpoint `GET /health`, middleware `X-API-Key` con aislamiento estricto de `tenant_id`, rate limiter por ventana móvil (`rate_limit_rpm`) y `POST /v1/proxy/tool-call`.
- **Motor determinista de políticas:** evaluación por prioridad, wildcards glob (`*`, `?`), guardrails integrados contra SQL destructivo (`DROP`, `DELETE`, `TRUNCATE`, `UPDATE` sin `WHERE`) y acceso a `.env`, flujo `REQUIRE_APPROVAL` con cola `PENDING` y registro obligatorio en `audit_logs`.
- **Control Plane API (`/v1/admin/*`):** endpoints autenticados con `X-Admin-Token` + `X-Tenant-Id` para listar tenants/agentes, CRUD de políticas, consulta de auditoría y aprobación/rechazo en vivo.
- **Dashboard SaaS (`apps/web`):** React + Vite + TypeScript + Tailwind con vistas de cola de aprobaciones, línea de tiempo de auditoría, editor de políticas y agentes registrados.
- **Simulador end-to-end y documentación viva:** `infra/docker/simulate.sh`, `README.md`, `LICENSE` (Apache-2.0), `.github/PULL_REQUEST_TEMPLATE.md`, `docs/adr/0001-rust-axum-proxy.md` y `docs/architecture.md`.
