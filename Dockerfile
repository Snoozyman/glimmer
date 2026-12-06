FROM rust:1.99-slim AS builder

RUN apt-get update && apt-get install -y pkg-config \
    libssl-dev \
    curl \
    unzip \
    && rm -rf /var/lib/apt/lists/*

# Install bun
RUN curl -fsSL https://bun.sh/install | bash
ENV PATH="/root/.bun/bin:${PATH}"

WORKDIR /app
COPY . .

# build.rs compiles the Vue frontend (bun build) into ./dist during cargo build,
# so this single image contains both the API and the UI. Only the web server and
# its shared core are built; the desktop app is not part of this image.
RUN cargo build --release --package wiz-web-ctrl

FROM debian:stable-slim AS runtime
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/*
COPY --from=builder /app/target/release/wiz-web-ctrl /usr/local/bin/
COPY --from=builder /app/dist/ /app/dist/

# Serve the built UI at / and the API at /api from this one server.
ENV WIZ_STATIC_PATH=/app/dist
ENV WIZ_BIND_ADDR=0.0.0.0:8080
ENV RUST_LOG=info
# The light list is saved here. Mount a volume at /data to keep it when the
# container is re-created.
ENV WIZ_STATE_PATH=/data/lights.json
VOLUME /data
EXPOSE 8080

CMD ["wiz-web-ctrl"]
