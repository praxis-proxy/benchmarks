# syntax=docker/dockerfile:1

# ------------------------------------------------------------------------------
# Stage 1: Build
# ------------------------------------------------------------------------------

FROM rust:1.100.1-alpine AS builder

RUN apk add --no-cache musl-dev

WORKDIR /src

# ------------------------------------------------------------------------------
# Cache Build
# ------------------------------------------------------------------------------

# Cache dependency builds: copy only manifests first, then
# create stub source files so `cargo build` resolves and
# compiles all dependencies without the real source code.
# See: https://shaneutt.com/blog/rust-fast-small-docker-image-builds/

COPY Cargo.toml Cargo.lock ./
COPY crates/bench/Cargo.toml crates/bench/Cargo.toml

RUN mkdir -p crates/bench/src \
    && echo '//! stub' > crates/bench/src/lib.rs \
    && printf '//! stub\nfn main() {}\n' > crates/bench/src/main.rs

RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    cargo build --locked --release -p praxis-proxy-benchmarks

# ------------------------------------------------------------------------------
# Cache Tricks
# ------------------------------------------------------------------------------

# Replace stubs with real source, then rebuild. Only the
# project crates recompile; all dependencies are cached.

COPY crates/bench/src crates/bench/src

# Touch the source files so cargo sees them as newer than
# the cached stub artifacts.
RUN find crates -name '*.rs' -exec touch {} +

# ------------------------------------------------------------------------------
# Build
# ------------------------------------------------------------------------------

RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    cargo build --locked --release -p praxis-proxy-benchmarks \
    && cp target/release/praxis-bench /usr/local/bin/praxis-bench

# ------------------------------------------------------------------------------
# Stage 2: Runtime
# ------------------------------------------------------------------------------

FROM alpine:3.25.0

LABEL org.opencontainers.image.source="https://github.com/praxis-proxy/benchmarks" \
    org.opencontainers.image.description="Generic Praxis proxy benchmark runner" \
    org.opencontainers.image.licenses="Apache-2.0"

# Pinned load generators and the target versions the harness shells out to.
ARG VEGETA_VERSION=12.13.0
ARG FORTIO_VERSION=1.77.0

# The runner orchestrates proxy containers through the host Docker daemon,
# so it needs the docker CLI plus the vegeta/fortio load generators. Mount
# the host socket and share its network at run time:
#
#   docker run --rm --network host \
#     -v /var/run/docker.sock:/var/run/docker.sock \
#     ghcr.io/praxis-proxy/benchmarks --image ghcr.io/praxis-proxy/praxis:latest
RUN set -eux; \
    apk add --no-cache ca-certificates docker-cli curl tar; \
    case "$(uname -m)" in \
      x86_64) GOARCH=amd64; \
        VEGETA_SHA=e8759ce45c14e18374bdccd3ba6068197bc3a9f9b7e484db3837f701b9d12e61; \
        FORTIO_SHA=30f126c7107efe90056b8343bf1db1e32e59c8fcd982e0383605e2fdf6de98d7;; \
      aarch64) GOARCH=arm64; \
        VEGETA_SHA=950381173a5575e25e8e086f36fc03bf65d61a2433329b48e41e1cb5e4133bba; \
        FORTIO_SHA=ee441a3e9070db49e8bab6416f87a1030fe4f2d267ea2dc0eae4c2a7345bb4a1;; \
      *) echo "unsupported architecture: $(uname -m)" >&2; exit 1;; \
    esac; \
    curl -sSfL -o /tmp/vegeta.tar.gz \
      "https://github.com/tsenart/vegeta/releases/download/v${VEGETA_VERSION}/vegeta_${VEGETA_VERSION}_linux_${GOARCH}.tar.gz"; \
    echo "${VEGETA_SHA}  /tmp/vegeta.tar.gz" | sha256sum -c; \
    tar xz -C /usr/local/bin -f /tmp/vegeta.tar.gz vegeta; \
    curl -sSfL -o /tmp/fortio.tgz \
      "https://github.com/fortio/fortio/releases/download/v${FORTIO_VERSION}/fortio-linux_${GOARCH}-${FORTIO_VERSION}.tgz"; \
    echo "${FORTIO_SHA}  /tmp/fortio.tgz" | sha256sum -c; \
    tar xz -C /usr/local/bin -f /tmp/fortio.tgz usr/bin/fortio --strip-components=2; \
    rm -f /tmp/vegeta.tar.gz /tmp/fortio.tgz

# Bundle the built-in comparison configs and point the resolver at them so
# the runner works without the source tree mounted.
COPY crates/bench/comparison /opt/praxis-bench/comparison
ENV PRAXIS_BENCH_CONFIG_DIR=/opt/praxis-bench/comparison/configs

COPY --from=builder --chown=root:root --chmod=0555 \
    /usr/local/bin/praxis-bench /usr/local/bin/praxis-bench

ENTRYPOINT ["praxis-bench"]
CMD ["--help"]
