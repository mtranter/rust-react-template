# syntax=docker/dockerfile:1

# ---- Stage 1: build the frontend (SPA embedded into the binary) ----
FROM node:24-slim AS frontend
RUN corepack enable
WORKDIR /app/frontend
COPY frontend/package.json frontend/pnpm-lock.yaml frontend/pnpm-workspace.yaml ./
RUN pnpm install --frozen-lockfile
COPY frontend/ ./
RUN pnpm run generate && pnpm run build

# ---- Stage 2: build the Rust server (embeds frontend/dist) ----
FROM rust:1.97.1-slim-bookworm AS backend
WORKDIR /app
ENV SQLX_OFFLINE=true
# Cache dependency compilation.
COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
COPY .sqlx ./.sqlx
# `describe_domain` embeds the checked-in Domain Graph (ADR 0056).
COPY docs/domain-graph.json ./docs/domain-graph.json
# The embedded frontend assets from stage 1.
COPY --from=frontend /app/frontend/dist ./frontend/dist
RUN cargo build --release --bin server --bin worker --bin migrate --features embed-frontend
# Non-prod images only: `docker build --build-arg SEED=true`. A separate build so
# the seed feature never unifies into the server binary.
ARG SEED=false
RUN mkdir out && cp target/release/server target/release/worker target/release/migrate out/ \
 && if [ "$SEED" = "true" ]; then \
      cargo build --release -p server --bin seed --features seed && cp target/release/seed out/; \
    fi

# ---- The embedder's model (ADR 0058), pinned and checksummed ----
FROM debian:bookworm-slim AS model
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates curl \
 && rm -rf /var/lib/apt/lists/*
COPY scripts/fetch-embedder-model.sh /fetch-embedder-model.sh
RUN /fetch-embedder-model.sh /models/bge-small-en-v1.5-q

# ---- Stage 3: runtime ----
# distroless/cc: glibc, tiny, no shell. Avoids musl's toolchain friction (ADR 0005).
FROM gcr.io/distroless/cc-debian12 AS runtime
# `migrate` and `seed` run as one-off pre-start tasks from this image, e.g. a
# Kubernetes init container with `command: ["/usr/local/bin/migrate"]`; `worker`
# runs as its own long-lived deployment, `command: ["/usr/local/bin/worker"]`.
COPY --from=backend /app/out/ /usr/local/bin/
COPY --from=model /models/ /usr/share/app/models/
ENV APP_EMBEDDER_MODEL_DIR=/usr/share/app/models/bge-small-en-v1.5-q
EXPOSE 8080
ENV APP_HOST=0.0.0.0 APP_PORT=8080 APP_ENV=prod
ENTRYPOINT ["/usr/local/bin/server"]
