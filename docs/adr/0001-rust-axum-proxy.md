# ADR 0001: Usar Rust + Axum + Tokio para el Data Plane de AgentFirewall

- **Estado:** Aceptado
- **Fecha:** 2026-12-29
- **Contexto del proyecto:** AgentFirewall — Hito 1 (MVP)

## Contexto

AgentFirewall actúa como un **proxy de seguridad y auditoría en línea** (Data Plane) interceptando cada invocación de herramientas y servidores MCP realizada por agentes de IA antes de su ejecución. En este camino crítico se requiere:

1. **Latencia mínima (overhead sub-milisegundo):** cada llamada a herramienta ya incurre en el tiempo del LLM y de la API externa; el firewall no debe degradar la experiencia.
2. **Seguridad de memoria y tipado estricto:** un fallo en el proxy que evalúa aislamiento `tenant_id` o parsing de argumentos compromete a todos los tenants.
3. **Alta concurrencia sin pausas de GC:** agentes autónomos disparan ráfagas paralelas de tool-calls (incluyendo polling de `approval_requests`).
4. **Huella mínima en contenedores:** facilitar despliegue self-hosted (open-core) y entornos reproducibles en laptops universitarias y VMs remotas.

Las dos alternativas principales evaluadas fueron **Python (FastAPI + uvicorn)** y **Rust (Axum + Tokio + SQLx)**.

## Decisión

Implementar `apps/proxy-rust` en **Rust** utilizando:

- **`axum` + `tokio`**: servidor HTTP asíncrono de alto rendimiento y manejo explícito de extractores/middleware.
- **`sqlx` (PostgreSQL, `tls-rustls`)**: *prepared statements* parametrizados y migraciones embebidas sin depender de `libssl` del sistema operativo.
- **`serde` + `regex`**: deserialización estricta y evaluación determinista de políticas sin ejecución dinámica.
- **`tracing`**: observabilidad estructurada con control estricto de qué campos se registran (redacción de credenciales).

Python se reserva eventualmente para scripts auxiliares o evals fuera del camino crítico, nunca para el proxy en línea.

## Comparativa frente a Python / FastAPI

| Criterio | Rust (`Axum` + `Tokio`) | Python (`FastAPI` + `uvicorn`) |
| --- | --- | --- |
| Latencia añadida en proxy (p99) | Sub-milisegundo, sin pausas de GC | Mayor overhead y jitter por GIL / GC |
| Consumo de RAM en reposo | ~10–25 MB en imagen `debian-slim` | ~80–200 MB+ por worker |
| Garantías de tipo/aislamiento | Verificación en tiempo de compilación (`Result`, `Option`, enums cerrados `PolicyAction`) | Validación en runtime (Pydantic) |
| Tamaño de imagen Docker final | Muy compacto (binario estático/slim multi-stage) | Más pesado (intérprete + sitio de paquetes) |
| Velocidad inicial de desarrollo | Curva más exigente y tiempos de compilación mayores | Prototipado más rápido |

## Consecuencias

### Positivas
- Mayor confiabilidad en la frontera de seguridad (`ALLOW` / `DENY` / `REQUIRE_APPROVAL` y verificación de `tenant_id`).
- Excelente historia técnica y diferenciador open-core frente a wrappers escritos únicamente en Python.
- Despliegue portátil vía contenedor multi-stage sin dependencias de runtime en la máquina host.

### Negativas y mitigación
- **Tiempos de compilación inicial en Docker:** mitigado con builds multi-stage, caché de capas y desarrollo continuo en **Antigravity Remote**.
- **Uso de `sqlx::query` en runtime en lugar de macros `query!`:** evita exigir una base de datos PostgreSQL activa durante `docker build`, manteniendo *prepared statements* y mapeo tipado con `#[derive(FromRow)]`.
