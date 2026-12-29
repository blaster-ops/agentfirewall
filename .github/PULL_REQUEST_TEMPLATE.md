## Resumen
<!-- Describe brevemente qué cambia este Pull Request y por qué. -->

## Tarea de ClickUp
- **ID / URL:** <!-- ej. https://app.clickup.com/t/... -->
- **Hito / Sprint:** MVP - Sprint 1

## Tipo de cambio
- [ ] `feat`: Nueva funcionalidad
- [ ] `fix`: Corrección de bug
- [ ] `chore`: Infraestructura, dependencias o mantenimiento
- [ ] `docs`: Documentación o ADR
- [ ] `test`: Pruebas unitarias o simuladores

## Checklist de seguridad (Obligatorio)
- [ ] Ninguna API key o secreto se almacena en texto plano (solo hashes SHA-256).
- [ ] Todas las consultas SQL usan *prepared statements* parametrizados (`sqlx::query`).
- [ ] Todas las operaciones multi-tenant validan y filtran estrictamente por `tenant_id`.
- [ ] No se imprimen `X-API-Key`, `X-Admin-Token`, `DATABASE_URL` ni secretos en logs (`tracing`).
- [ ] No se incluyó `.env` ni credenciales reales en el commit (`.env.example` actualizado si aplica).

## Verificación
- [ ] `cargo test` pasa en `apps/proxy-rust`
- [ ] `npm run build` pasa en `apps/web`
- [ ] `docker compose up --build` levanta `postgres`, `proxy` y `web` en estado saludable
- [ ] `./infra/docker/simulate.sh` pasa todas las aserciones (`401`, `ALLOW`, `DENY`, `REQUIRE_APPROVAL`)
