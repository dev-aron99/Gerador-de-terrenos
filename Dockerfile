# Stage 1: Build React + Three.js Frontend
FROM node:22-slim AS frontend-builder
WORKDIR /app/frontend
COPY frontend/package*.json ./
RUN npm ci
COPY frontend/ ./
RUN npm run build

# Stage 2: Build Rust Terrain & Anvil Engine
FROM rust:slim-bookworm AS backend-builder
WORKDIR /app/backend
COPY backend/Cargo.toml ./
# Cache dependencies cleanly
RUN mkdir src && echo "fn main() {}" > src/main.rs && cargo build --release && rm -rf src
COPY backend/src ./src
RUN rm -rf target/release/terraforge-backend target/release/deps/terraforge_backend* && cargo build --release

# Stage 3: Minimal VPS Production Image
FROM debian:bookworm-slim
WORKDIR /app
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates && rm -rf /var/lib/apt/lists/*
COPY --from=backend-builder /app/backend/target/release/terraforge-backend /app/terraforge-backend
COPY --from=frontend-builder /app/frontend/dist /app/static

ENV PORT=8080
ENV DATA_DIR=/app/data
ENV STATIC_DIR=/app/static
ENV RUST_LOG=terraforge_backend=info

EXPOSE 8080
VOLUME ["/app/data"]

CMD ["/app/terraforge-backend"]
