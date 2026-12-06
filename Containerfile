# syntax=docker/dockerfile:1@sha256:572cebbc2b15e6f84c077742952674889cb63cd5e9b80abdffcbe587b6f19183
#
# Multi-stage image build; CI runs `docker buildx build -f Containerfile .` (SBOM and provenance come
# from buildx). Both base images are pinned by digest; Renovate bumps tag and digest together.
# The Rust version of the build stage must equal `channel` in rust-toolchain.toml (`devenv test`
# checks it).

FROM rust:1.100.1-slim-trixie@sha256:391b75c3f92c9be38199a8c5b93a4e05394f1b33e288aac99f327706f918a578 AS build
ARG BIN=notes-stats
WORKDIR /src
# Only what the build needs: the toolchain is the one of the image, not rust-toolchain.toml
# (rustup would otherwise install the components of that file).
COPY Cargo.toml Cargo.lock ./
COPY src ./src
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    cargo build --locked --release \
    && install -D "target/release/${BIN}" /out/app

# distroless: no shell, no package manager; glibc, libgcc and CA certificates; user 65532.
FROM gcr.io/distroless/cc-debian13:nonroot@sha256:46bae1955087b0be4992274c775bbc94896c664fad4a45c0ab0cbbb6d4cf47ea
COPY --from=build /out/app /app
USER 65532:65532
ENTRYPOINT ["/app"]
