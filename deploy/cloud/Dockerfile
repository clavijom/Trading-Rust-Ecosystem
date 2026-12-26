# Dockerfile de despliegue de la API en la nube (TraderApp)
# Base: Rust oficial (slim) para compilar y ejecutar el binario Release.

FROM rust:1.75-slim AS builder

WORKDIR /app

# Instalar dependencias de sistema necesarias para compilar
RUN apt-get update && apt-get install -y \
    pkg-config \
    libssl-dev \
    && rm -rf /var/lib/apt/lists/*

# Copiar manifiestos y descargar dependencias (capa de caché)
COPY Cargo.toml ./
COPY crates/shared_contracts/Cargo.toml ./crates/shared_contracts/Cargo.toml
COPY crates/api/Cargo.toml ./crates/api/Cargo.toml

# Crear fuentes dummy para precachear dependencias
RUN mkdir -p crates/shared_contracts/src crates/api/src
RUN echo "fn main() {}" > crates/shared_contracts/src/lib.rs
RUN echo "fn main() {}" > crates/api/src/main.rs

# Construir dependencias (se reusa si no cambian los manifiestos)
RUN cargo build --release

# Copiar fuentes reales y reconstruir
COPY crates/shared_contracts/src ./crates/shared_contracts/src
COPY crates/api/src ./crates/api/src

RUN touch crates/shared_contracts/src/lib.rs crates/api/src/main.rs && \
    cargo build --release --bin api

# Imagen final: ejecutar el binario Release
FROM debian:bookworm-slim

RUN apt-get update && apt-get install -y \
    ca-certificates \
    libssl3 \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /app

COPY --from=builder /app/target/release/api /app/api

# Directorio de datos (base de datos SQLite)
VOLUME ["/app/data"]

# Puerto de la API
EXPOSE 8080

ENV API_HOST=0.0.0.0
ENV API_PORT=8080

# El .env debe montarse o inyectarse en tiempo de ejecución (no se commitean secretos)
COPY .env.example .env.example

ENTRYPOINT ["./api"]
