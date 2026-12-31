# syntax=docker/dockerfile:1
# Build from the repository root:
#   docker buildx build -f docker/Dockerfile \
#     --build-arg VERSION=0.1.0 --build-arg REVISION=$(git rev-parse HEAD) \
#     --build-arg MXL_REVISION=218ddaa0a08c12ffe75fc475ae65aa3d9eef16d7 \
#     --build-context mxl=/opt/mxl -t mxl-audio-cross:dev .
#
# libmxl is built separately (scripts/build-mxl.sh). Pass its install tree
# (with lib/) as the named build context "mxl". Without it the default stage
# below is empty, which is enough for the CI smoke test (--version).

# Default for the "mxl" context: an empty tree. Override with --build-context.
FROM scratch AS mxl

FROM rust:1-bookworm AS build
WORKDIR /src
# bindgen (official MXL Rust bindings) needs libclang; cargo fetches the bindings from GitHub.
RUN apt-get update && apt-get install -y --no-install-recommends libclang-dev git \
    && rm -rf /var/lib/apt/lists/*
# Cache dependencies first.
COPY Cargo.toml Cargo.lock ./
RUN mkdir src && echo 'fn main() {}' > src/main.rs && echo '' > src/lib.rs \
    && cargo build --release --locked ; rm -rf src
COPY src ./src
# The binary may embed the WebUI and the manual (TODO_: confirm in src/api.rs).
COPY web ./web
COPY docs ./docs
# Make cargo see the new sources.
RUN touch src/main.rs src/lib.rs && cargo build --release --locked \
    && strip target/release/mxl-audio-cross

FROM debian:bookworm-slim AS runtime
ARG VERSION=0.0.0
ARG REVISION=unknown
ARG MXL_REVISION=unknown
LABEL org.opencontainers.image.title="mxl-audio-cross" \
      org.opencontainers.image.description="MXL NMOS Audio Cross: an audio crosspoint function container for MXL" \
      org.opencontainers.image.source="https://github.com/reckja/mxl-audio-cross" \
      org.opencontainers.image.licenses="MIT" \
      org.opencontainers.image.version="${VERSION}" \
      org.opencontainers.image.revision="${REVISION}" \
      io.dmf.mxl.revision="${MXL_REVISION}"
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && mkdir -p /config /opt/mxl/lib \
    && chown 1000:1000 /config
COPY --from=mxl / /opt/mxl/
COPY --from=build /src/target/release/mxl-audio-cross /usr/local/bin/mxl-audio-cross
ENV LD_LIBRARY_PATH=/opt/mxl/lib \
    STATE_DIR=/config \
    LOG_LEVEL=info
USER 1000:1000
VOLUME ["/config"]
# Ports: TODO_ (WEB_PORT and NMOS_PORT defaults are not fixed yet).
ENTRYPOINT ["/usr/local/bin/mxl-audio-cross"]
