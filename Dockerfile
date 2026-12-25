# syntax=docker/dockerfile:1
#
# Headless Mbox Viewer: the command line and the MCP server, no window (Cargo feature "gui" off).
# Spec: docs/superpowers/specs/2026-12-07-headless-build-and-docker-design.md
#
#   docker build -t mbox-viewer .
#   docker run --rm -v mbox-viewer-state:/state -v "$PWD:/data:ro" mbox-viewer --index /data/Inbox.mbox
#
# Every persistent file (mailbox list, indexes, imports, tags and folders, settings, MCP token,
# logs, audit log, AI search model) lives under /state/com.mboxviewer.viewer: keep /state in a
# volume. Mail files are mounted under /data, always at the same path.
#
# A release compiles the executable (default BINARY_IMAGE: the builder stage); the weekly refresh
# passes BINARY_IMAGE=ghcr.io/baptgb/mbox-viewer:X.Y.Z and reuses the published executable.
# Spec: docs/superpowers/specs/2026-12-08-self-maintaining-updates-design.md, section 6.3.

ARG BINARY_IMAGE=builder

FROM rust:1.100-bookworm AS builder
WORKDIR /src/src-tauri
COPY src-tauri/Cargo.toml src-tauri/Cargo.lock src-tauri/build.rs ./
COPY src-tauri/src ./src
COPY src-tauri/icons/128x128@2x.png ./icons/128x128@2x.png
RUN --mount=type=cache,id=mbox-viewer-cargo-registry,target=/usr/local/cargo/registry,sharing=locked \
    --mount=type=cache,id=mbox-viewer-target,target=/src/src-tauri/target,sharing=locked \
    cargo build --release --locked --no-default-features \
 && install -D -m 0755 target/release/mbox-viewer /usr/local/bin/mbox-viewer

FROM ${BINARY_IMAGE} AS binary

FROM debian:bookworm-slim
ARG VERSION=dev
LABEL org.opencontainers.image.title="Mbox Viewer (headless)" \
      org.opencontainers.image.description="Index, search, read, tag and export mbox files, Google Takeout archives and Maildir folders from the command line, and serve them to AI assistants over MCP (stdio). No window." \
      org.opencontainers.image.source="https://github.com/baptgb/mbox-viewer" \
      org.opencontainers.image.url="https://baptgb.github.io/mbox-viewer/" \
      org.opencontainers.image.documentation="https://baptgb.github.io/mbox-viewer/docs/command-line/docker.html" \
      org.opencontainers.image.licenses="MIT" \
      org.opencontainers.image.version="${VERSION}"
RUN apt-get update \
 && DEBIAN_FRONTEND=noninteractive apt-get upgrade -y \
 && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends ca-certificates tzdata \
 && rm -rf /var/lib/apt/lists/* \
 && groupadd --gid 1000 mbox \
 && useradd --uid 1000 --gid 1000 --home-dir /state --no-create-home --shell /usr/sbin/nologin mbox \
 && mkdir -p /state /data \
 && chown 1000:1000 /state /data \
 && chmod 0700 /state
COPY --from=binary /usr/local/bin/mbox-viewer /usr/local/bin/mbox-viewer
COPY LICENSE /usr/share/doc/mbox-viewer/LICENSE
ENV HOME=/state \
    XDG_DATA_HOME=/state \
    XDG_CONFIG_HOME=/state/config \
    XDG_CACHE_HOME=/state/cache
VOLUME /state
WORKDIR /data
USER 1000:1000
ENTRYPOINT ["mbox-viewer"]
CMD ["--help"]
