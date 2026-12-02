FROM rust:1.95-slim-trixie AS build
WORKDIR /src

RUN apt-get update \
    && apt-get install -y --no-install-recommends protobuf-compiler libprotobuf-dev \
    && rm -rf /var/lib/apt/lists/*

ENV SQLX_OFFLINE=true

COPY . .

RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    cargo build --release --locked --workspace \
    && mkdir /out && cp target/release/css-api target/release/css-migrate \
        target/release/css-worker-processor /out/

FROM gcr.io/distroless/cc-debian13:nonroot AS api
WORKDIR /app

COPY --from=build /out/ /app/

EXPOSE 50051 8080
ENTRYPOINT ["/app/css-api"]

FROM debian:trixie-slim AS worker-processor

RUN apt-get update \
    && apt-get install -y --no-install-recommends \
        ffmpeg libimage-exiftool-perl ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && groupadd --gid 10001 worker \
    && useradd --uid 10001 --gid 10001 --no-create-home \
        --shell /usr/sbin/nologin worker

WORKDIR /app

COPY --from=build /out/css-worker-processor /app/css-worker-processor

USER worker

ENV CSS_WORKER_TMP_DIR=/tmp/css-worker

ENTRYPOINT ["/app/css-worker-processor"]
