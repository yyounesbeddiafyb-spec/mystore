# ==============================================================================
# Stage 1: Hardened Rust Builder (Edition 2024)
# ==============================================================================
FROM rust:1-bookworm AS builder

WORKDIR /app

# Cache dependency compilation separately from source code
COPY Cargo.toml Cargo.lock ./
RUN mkdir -p src && echo "fn main() {}" > src/main.rs && echo "" > src/lib.rs
RUN cargo build --release && rm -rf src

# Build real production binary
COPY migrations ./migrations
COPY src ./src
RUN touch src/lib.rs src/main.rs && cargo build --release --locked \
    && strip /app/target/release/mystore-server

# ==============================================================================
# Stage 2: Minimal Distroless Runtime (Non-Root, Zero Shell, Zero Package Mgr)
# ==============================================================================
FROM gcr.io/distroless/cc-debian12:nonroot

COPY --from=builder /app/target/release/mystore-server /usr/local/bin/mystore-server

USER nonroot:nonroot
EXPOSE 8080

ENTRYPOINT ["/usr/local/bin/mystore-server"]
CMD ["serve"]
