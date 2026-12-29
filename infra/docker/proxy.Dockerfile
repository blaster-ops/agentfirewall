# syntax=docker/dockerfile:1

FROM rust:1-bookworm AS builder
WORKDIR /usr/src/app

COPY apps/proxy-rust/Cargo.toml apps/proxy-rust/Cargo.lock ./
COPY apps/proxy-rust/migrations ./migrations
COPY apps/proxy-rust/src ./src

RUN cargo build --release --locked

FROM debian:bookworm-slim AS runtime
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --create-home --shell /usr/sbin/nologin appuser

WORKDIR /app
COPY --from=builder /usr/src/app/target/release/agentfirewall-proxy /usr/local/bin/agentfirewall-proxy
COPY infra/docker/seed.sql /app/seed.sql

USER appuser
EXPOSE 8080

CMD ["/usr/local/bin/agentfirewall-proxy"]
