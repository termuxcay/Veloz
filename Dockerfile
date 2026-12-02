FROM rust:1.85-slim-bookworm AS builder
WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY src ./src
RUN cargo build --release

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates \
    ffmpeg \
    python3 \
    python3-pip \
    && pip3 install --no-cache-dir --break-system-packages yt-dlp \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /app
COPY --from=builder /app/target/release/veloz /usr/local/bin/veloz
COPY static ./static

ENV VELOZ_ADDR=0.0.0.0:8181
ENV VELOZ_STATIC=/app/static
ENV VELOZ_DOWNLOADS=/app/downloads
EXPOSE 8181

CMD ["veloz"]
