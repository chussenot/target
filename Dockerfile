# The image of `target` (docs/explanation/architecture.md §9): one static binary, the CA bundle it
# verifies the catalog's certificate with and an empty data directory, on no base image.
#
#   docker build --tag target:0.3.0 .
#
# The binary is built in the first stage, by the toolchain of rust-toolchain.toml
# (scripts/pins_test.sh keeps the two versions in step), for musl, so linked statically.
# The base image is pinned by digest: a bump edits the tag and the digest together.
#
# Behind a proxy that re-signs TLS (a Claude Code cloud session), the build needs the
# network of the host, the proxy and its CA: `scripts/image.sh` passes them. The CA is a build
# secret, read by cargo in that one step: it is in no layer and not in the image.
#
# `--target mock-catalog` builds a second, test-only image: the stand-in catalog of the
# deployment smoke test (scripts/smoke.sh). The default target is the product.

FROM rust:1.100.1-alpine3.25@sha256:1906bb6dd3d6de828a5b0707f06fb35c1f1de4e79c3bceb0193df54e7caa6d32 AS build
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY crates crates
# Symbols are stripped in the image only: the release profile of the workspace keeps them.
ENV CARGO_PROFILE_RELEASE_STRIP=symbols
RUN --mount=type=secret,id=ca \
    --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    if [ -s /run/secrets/ca ]; then export CARGO_HTTP_CAINFO=/run/secrets/ca; fi \
    && cargo build --release --locked -p target-cli --bin target \
    && cp target/release/target /target \
    # The data directory of the image, empty, owned by the user the image runs as.
    && mkdir /data && chown 65532:65532 /data

FROM build AS build-mock-catalog
RUN --mount=type=secret,id=ca \
    --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    if [ -s /run/secrets/ca ]; then export CARGO_HTTP_CAINFO=/run/secrets/ca; fi \
    && cargo build --release --locked -p target-cli --example mock_catalog \
    && cp target/release/examples/mock_catalog /mock-catalog

# Test only: never deploy it. It answers the catalog API with the entities of one file.
FROM scratch AS mock-catalog
COPY --from=build-mock-catalog /mock-catalog /mock-catalog
USER 65532:65532
EXPOSE 7007
ENTRYPOINT ["/mock-catalog"]

FROM scratch AS target
LABEL org.opencontainers.image.title="target" \
      org.opencontainers.image.description="TARGET: read-only analysis of the dependencies a Backstage catalog declares"
COPY --from=build /etc/ssl/certs/ca-certificates.crt /etc/ssl/certs/ca-certificates.crt
COPY --from=build /target /usr/local/bin/target
COPY --from=build --chown=65532:65532 /data /data
# No user database in the image: the user and the group are numbers. Not root.
USER 65532:65532
ENV TARGET_DATA_DIR=/data
# The only path the service writes to. Run the container with a read-only root filesystem.
VOLUME ["/data"]
EXPOSE 8080
ENTRYPOINT ["/usr/local/bin/target"]
# Anything but loopback needs TARGET_API_TOKEN in the environment: without it this refuses to start.
CMD ["serve", "--listen", "0.0.0.0:8080"]
