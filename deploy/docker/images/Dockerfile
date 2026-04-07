# Multi-stage build for synthetic-data-generator
FROM rust:1.90-slim AS builder

# Install build dependencies (cmake + sasl for rdkafka cmake-build)
RUN apt-get update && apt-get install -y \
    pkg-config \
    libssl-dev \
    ca-certificates \
    cmake \
    build-essential \
    libsasl2-dev \
    zlib1g-dev \
    libcurl4-openssl-dev \
    && rm -rf /var/lib/apt/lists/*

# Set working directory
WORKDIR /workspace

# Copy workspace files for dependency caching
COPY ./Cargo.toml ./Cargo.lock ./
COPY ./crates/syngen-core/Cargo.toml ./crates/syngen-core/
COPY ./crates/syngen-infrastructure/Cargo.toml ./crates/syngen-infrastructure/
COPY ./crates/syngen-application/Cargo.toml ./crates/syngen-application/
COPY ./crates/syngen-cli/Cargo.toml ./crates/syngen-cli/
COPY ./crates/syngen-streaming/Cargo.toml ./crates/syngen-streaming/
COPY ./crates/syngen-kafka/Cargo.toml ./crates/syngen-kafka/

# Create dummy source files for dependency caching
RUN mkdir -p ./crates/syngen-core/src && \
    mkdir -p ./crates/syngen-infrastructure/src && \
    mkdir -p ./crates/syngen-infrastructure/benches && \
    mkdir -p ./crates/syngen-application/src && \
    mkdir -p ./crates/syngen-cli/src && \
    mkdir -p ./crates/syngen-streaming/src && \
    mkdir -p ./crates/syngen-kafka/src && \
    echo "fn main() {}" > ./crates/syngen-cli/src/main.rs && \
    echo "pub fn dummy() {}" > ./crates/syngen-core/src/lib.rs && \
    echo "pub fn dummy() {}" > ./crates/syngen-infrastructure/src/lib.rs && \
    echo "pub fn dummy() {}" > ./crates/syngen-application/src/lib.rs && \
    echo "pub fn dummy() {}" > ./crates/syngen-streaming/src/lib.rs && \
    echo "pub fn dummy() {}" > ./crates/syngen-kafka/src/lib.rs && \
    echo "fn main() {}" > ./crates/syngen-infrastructure/benches/generation.rs && \
    echo "fn main() {}" > ./crates/syngen-infrastructure/benches/export.rs

# Build dependencies (cached layer)
RUN cargo build --release --locked --bin syngen && \
    rm -rf */src && \
    rm -f target/release/syngen target/release/deps/syngen-* target/release/deps/libsynthetic_data_*

# Copy actual source code
COPY ./ ./

# Build the actual binary (touch sources to invalidate cargo fingerprints)
RUN find . -name "*.rs" -exec touch {} + && \
    cargo build --release --locked --bin syngen && \
    cp target/release/syngen /usr/local/bin/syngen

# Runtime stage (trixie to match builder's glibc)
FROM debian:trixie-slim

LABEL maintainer="Fabio Caffarello <fabio.caffarello@gmail.com>"
LABEL version="0.1.0"
LABEL description="syngen - High-performance synthetic data generator"
LABEL org.opencontainers.image.source="https://github.com/fabio-caffarello/syngen"

# Install runtime dependencies (curl required for Docker health checks)
RUN apt-get update && apt-get install -y \
    ca-certificates \
    libssl3t64 \
    curl \
    && rm -rf /var/lib/apt/lists/*

# Create app user
RUN useradd -m -u 1000 appuser && \
    mkdir -p /app/data /app/config /app/output && \
    chown -R appuser:appuser /app

# Copy binary from builder
COPY --from=builder /usr/local/bin/syngen /usr/local/bin/syngen

# Set working directory
WORKDIR /app

# Switch to non-root user
USER appuser

# Default entrypoint — compose overrides CMD with specific subcommands
ENTRYPOINT ["/usr/local/bin/syngen"]
CMD ["--help"]
