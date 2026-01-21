# -------- Build stage --------
FROM rust:1.91 AS builder
WORKDIR /app

COPY Cargo.toml Cargo.lock ./
COPY src ./src
COPY public ./public

RUN cargo build --release

# -------- Runtime stage --------
FROM debian:bookworm-slim
WORKDIR /app

RUN apt-get update && apt-get install -y ca-certificates && rm -rf /var/lib/apt/lists/*

COPY --from=builder /app/target/release/quietfocus_backend /app/quietfocus_backend
COPY --from=builder /app/public /app/public

EXPOSE 3000
CMD ["/app/quietfocus_backend"]
