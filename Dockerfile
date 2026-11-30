# fsr in a container: `docker run --rm -v "$PWD:/work" ghcr.io/agrublev/fsr run test`
# Build: docker build -t fsr .
FROM rust:1-alpine AS build
RUN apk add --no-cache musl-dev
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY src ./src
COPY tests/support ./tests/support
COPY Readme.md ./
RUN cargo build --release --locked --bin fsr

# bash for ```bash blocks; git for `fsr commit` and `fsr branch`.
FROM alpine:3
RUN apk add --no-cache bash git
COPY --from=build /src/target/release/fsr /usr/local/bin/fsr
WORKDIR /work
ENTRYPOINT ["fsr"]
CMD ["list", "--plain"]
