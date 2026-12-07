# -------- STAGE 1: SolidJS studio (frontendv2) --------
# Served at /studio when DASHBOARD=spa (settings.dashboard). Vite 8 needs Node >= 22.12.
FROM node:22-bookworm-slim AS studio

WORKDIR /usr/src/frontendv2

# Cache dependencies
COPY frontendv2/package.json frontendv2/package-lock.json ./
RUN npm ci

# The studio's translations stay in the Rust app (it imports ../assets/i18n)
COPY assets/i18n /usr/src/assets/i18n
COPY frontendv2/ ./
RUN npm run build

# -------- STAGE 2: Builder --------
# Same Rust as development (rustup stable); bookworm like the runtime image.
FROM lukemathwalker/cargo-chef:latest-rust-1.100.1-bookworm AS builder

WORKDIR /usr/src

# Install linker, C compiler, and MUSL tools for static linking
RUN apt-get update && apt-get install -y --no-install-recommends \
    lld clang musl-tools ca-certificates curl unzip xz-utils \
    && rm -rf /var/lib/apt/lists/*

# Install Bun
RUN curl -fsSL https://bun.sh/install | bash
ENV PATH="/root/.bun/bin:${PATH}"

# Cache build dependencies, for the musl target the binary is built for
COPY Cargo.toml Cargo.lock ./
COPY migration/Cargo.toml ./migration/Cargo.toml
RUN rustup target add x86_64-unknown-linux-musl
RUN cargo chef prepare --recipe-path recipe.json
RUN cargo chef cook --release --target x86_64-unknown-linux-musl --recipe-path recipe.json

# Copy source and build
COPY . .
WORKDIR /usr/src/frontend
RUN bun install && bun run build
WORKDIR /usr/src
RUN cargo build --release --target x86_64-unknown-linux-musl --locked

# Download static ffmpeg binary only
WORKDIR /tmp
RUN curl -L https://johnvansickle.com/ffmpeg/releases/ffmpeg-release-amd64-static.tar.xz \
  | tar -xJf - --wildcards --strip-components=1 '*/ffmpeg'

# Set permissions manually (if needed at build time):
RUN chmod +x /usr/src/target/x86_64-unknown-linux-musl/release/replicapixel-cli /tmp/ffmpeg

# -------- STAGE 3: Runtime --------
# The digest pins the image (bookworm-slim of 2026-11-24); the tag only
# documents it. Update it for security fixes.
FROM debian:bookworm-slim@sha256:e67eeead736ff7bbe258ef088bff683635c561b1fcfefad0806c1df4ab49ce0e AS runtime

# Set working directory
WORKDIR /usr/src

# Install only what's needed for runtime
RUN apt-get update && apt-get install -y --no-install-recommends \
    wget curl ca-certificates \
    && rm -rf /var/lib/apt/lists/*

# Create a non-root user
RUN adduser --disabled-password --gecos "" appuser

# 🔧 Create storage directory and give ownership to `appuser`
RUN mkdir -p /usr/src/storage && chown -R appuser:appuser /usr/src/storage

# Copy runtime files from builder
COPY --from=builder /usr/src/assets ./assets
COPY --from=builder /usr/src/config ./config
COPY --from=studio /usr/src/frontendv2/dist ./frontendv2/dist
COPY --from=builder /tmp/ffmpeg /usr/local/bin/ffmpeg
COPY --from=builder /usr/src/target/x86_64-unknown-linux-musl/release/replicapixel-cli /replicapixel

# Expose the Loco app port
EXPOSE 3000

# 🔐 Switch to non-root user (after storage is owned)
USER appuser

# Entrypoint
ENTRYPOINT ["/replicapixel"]
CMD ["start", "--server-and-worker", "-e", "production"]
