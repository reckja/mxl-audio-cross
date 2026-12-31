# syntax=docker/dockerfile:1
# Build from the repository root:
#   docker buildx build -f docker/Dockerfile \
#     --build-arg VERSION=0.1.0 --build-arg REVISION=$(git rev-parse HEAD) \
#     --build-arg MXL_REVISION=218ddaa0a08c12ffe75fc475ae65aa3d9eef16d7 \
#     -t mxl-audio-cross:dev .
#
# libmxl is built inside the image on the same base as the runtime (Ubuntu 24.04), so the C++ runtime libraries match.
FROM ubuntu:26.04 AS mxl
ARG MXL_REVISION=218ddaa0a08c12ffe75fc475ae65aa3d9eef16d7
ENV MXL_REVISION=${MXL_REVISION}
COPY scripts /scripts
RUN /scripts/build-mxl.sh /opt/mxl

FROM ubuntu:26.04 AS build
WORKDIR /src
# bindgen (official MXL Rust bindings) needs libclang; cargo fetches the bindings from GitHub.
RUN apt-get update && apt-get install -y --no-install-recommends build-essential curl git ca-certificates pkg-config libclang-dev \
    && rm -rf /var/lib/apt/lists/*
RUN curl -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain stable
ENV PATH=/root/.cargo/bin:$PATH
# Cache dependencies first.
COPY Cargo.toml Cargo.lock ./
RUN mkdir src && echo 'fn main() {}' > src/main.rs && echo '' > src/lib.rs \
    && cargo build --release --locked ; rm -rf src
COPY src ./src
# The binary embeds the WebUI and the manual.
COPY web ./web
COPY docs ./docs
# Make cargo see the new sources.
RUN touch src/main.rs src/lib.rs && cargo build --release --locked \
    && strip target/release/mxl-audio-cross

FROM ubuntu:26.04 AS runtime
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
COPY --from=mxl /opt/mxl/lib/ /opt/mxl/lib/
COPY --from=build /src/target/release/mxl-audio-cross /usr/local/bin/mxl-audio-cross
ENV LD_LIBRARY_PATH=/opt/mxl/lib \
    STATE_DIR=/config \
    LOG_LEVEL=info
USER 1000:1000
VOLUME ["/config"]
# Ports: TODO_ (WEB_PORT and NMOS_PORT defaults are not fixed yet).
ENTRYPOINT ["/usr/local/bin/mxl-audio-cross"]
