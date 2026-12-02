# Amplivoca API — multi-stage build. Migrations are compiled into the binary and run on start.
FROM rust:1-bookworm AS build
WORKDIR /app
COPY . .
RUN cargo build --release -p server

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 10001 amplivoca
COPY --from=build /app/target/release/server /usr/local/bin/amplivoca-api
USER amplivoca
ENV RUST_LOG=info,sqlx=warn
EXPOSE 8080
CMD ["amplivoca-api"]
