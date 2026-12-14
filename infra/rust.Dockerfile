# Builds koy-api or koy-relayer: --build-arg BIN=koy-api
FROM docker.io/library/rust:1.97-slim-trixie AS build
ARG BIN
WORKDIR /src
RUN apt-get update && apt-get install -y --no-install-recommends pkg-config build-essential && rm -rf /var/lib/apt/lists/*
COPY Cargo.toml Cargo.lock ./
COPY crates crates
COPY services services
COPY data data
RUN cargo build --release --locked -p ${BIN} && cp target/release/${BIN} /koy

FROM docker.io/library/debian:trixie-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates curl && rm -rf /var/lib/apt/lists/* \
 && useradd --uid 10001 --no-create-home koy && install -d -o koy /data
COPY --from=build /koy /usr/local/bin/koy
USER koy
ENTRYPOINT ["/usr/local/bin/koy"]
