# syntax=docker/dockerfile:1

# --- Stage 1: Build Svelte 5 Web UI (embedded into binary via rust-embed) ---
FROM node:22-alpine AS web-builder
WORKDIR /app/web
COPY web/package.json web/package-lock.json ./
RUN npm ci --no-audit --no-fund
COPY web/ ./
RUN npm run build

# --- Stage 2: Build static x86_64 musl RustDrive binary (no AVX/AVX2) ---
FROM rust:1.83-bookworm AS rust-builder
RUN apt-get update && apt-get install -y --no-install-recommends \
        musl-tools \
        pkg-config \
    && rm -rf /var/lib/apt/lists/* \
    && rustup target add x86_64-unknown-linux-musl

# Enforce baseline x86-64 without AVX/AVX2 for Core i7-620M compatibility
ENV RUSTFLAGS="-C target-cpu=x86-64 -C target-feature=-avx,-avx2"

WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY .cargo ./.cargo
COPY crates ./crates
COPY --from=web-builder /app/web/dist ./web/dist

RUN cargo build --release --locked --target x86_64-unknown-linux-musl --bin rustdrive-server \
    && cp target/x86_64-unknown-linux-musl/release/rustdrive-server /tmp/rustdrive \
    && strip /tmp/rustdrive

# --- Stage 3: Minimal Debian Slim Runtime ---
FROM debian:bookworm-slim AS runtime
RUN apt-get update && apt-get install -y --no-install-recommends \
        ca-certificates \
        curl \
        sqlite3 \
        tzdata \
    && rm -rf /var/lib/apt/lists/* \
    && groupadd --system rustdrive \
    && useradd --system --gid rustdrive --no-create-home --home-dir /var/lib/rustdrive --shell /usr/sbin/nologin rustdrive \
    && mkdir -p /var/lib/rustdrive/tmp /var/cache/rustdrive/thumbs /mnt/data/blobs /mnt/data/backups /etc/rustdrive /run/rustdrive/tunnel \
    && chown -R rustdrive:rustdrive /var/lib/rustdrive /var/cache/rustdrive /mnt/data /etc/rustdrive /run/rustdrive/tunnel \
    && chown root:rustdrive /run/rustdrive \
    && chmod 0750 /run/rustdrive /run/rustdrive/tunnel

COPY --from=rust-builder /tmp/rustdrive /usr/local/bin/rustdrive
COPY deploy/rustdrive.toml.example /etc/rustdrive/rustdrive.toml

USER rustdrive
WORKDIR /var/lib/rustdrive

ENV RUSTDRIVE_ADDR=0.0.0.0:8181
ENV RUSTDRIVE_CONFIG=/etc/rustdrive/rustdrive.toml

VOLUME ["/var/lib/rustdrive", "/var/cache/rustdrive", "/mnt/data/blobs"]
EXPOSE 8181

HEALTHCHECK --interval=30s --timeout=3s --start-period=5s --retries=3 \
    CMD curl -fsS http://127.0.0.1:8181/health || exit 1

ENTRYPOINT ["/usr/local/bin/rustdrive"]
CMD ["serve", "--config", "/etc/rustdrive/rustdrive.toml"]
