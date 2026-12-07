# syntax=docker/dockerfile:1

# ---------------------------------------------------------------------------
# Stage 1: the frontend
#
# The web build is the desktop frontend with `@tauri-apps/*` aliased to
# browser shims, so it needs the whole `src/` tree and the workspace config.
# The output is plain JavaScript, identical for every architecture, so this
# stage always runs on the builder's own platform.
# ---------------------------------------------------------------------------
FROM --platform=$BUILDPLATFORM node:24-bookworm-slim AS frontend
WORKDIR /src

COPY package.json package-lock.json ./
RUN npm ci

COPY index.html tsconfig.json tsconfig.app.json tsconfig.node.json tsconfig.web.json ./
COPY vite.web.config.mts ./
COPY web-shims ./web-shims
COPY src ./src
# `src/shared/constants/webhook.ts` imports a JSON file from this crate.
COPY crates/application-activity/src/notification/webhook-generic-fields.json ./crates/application-activity/src/notification/webhook-generic-fields.json
# `vite.web.config.mts` reads the upstream version from here, and its favicon
# plugin bundles the icons below.
COPY src-tauri/tauri.conf.json ./src-tauri/tauri.conf.json
COPY src-tauri/icons/icon.ico src-tauri/icons/32x32.png src-tauri/icons/128x128.png ./src-tauri/icons/
# `vite.web.config.mts` reads the web host version from here.
COPY crates/host-web/Cargo.toml ./crates/host-web/Cargo.toml

RUN npm run build:web

# ---------------------------------------------------------------------------
# Stage 2: the host
#
# `vrcx-0-host-web` depends only on host-neutral crates, so no webkit or
# glib development packages are needed. aws-lc-sys does need a C toolchain
# and cmake.
#
# The build cross-compiles instead of running under emulation, which is what
# keeps the arm64 image from taking an hour to build.
# ---------------------------------------------------------------------------
FROM --platform=$BUILDPLATFORM rust:1-bookworm AS backend
WORKDIR /src

RUN apt-get update \
    && apt-get install --no-install-recommends -y \
        cmake \
        g++ \
        gcc-aarch64-linux-gnu \
        g++-aarch64-linux-gnu \
        pkg-config \
    && rm -rf /var/lib/apt/lists/*

COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
COPY src-tauri ./src-tauri
# `crates/i18n/build.rs` compiles the UI strings into the host at build time.
COPY src/localization ./src/localization

# No default here on purpose: BuildKit injects TARGETARCH for the requested
# platform, and a default would silently override it (an `ARG TARGETARCH=amd64`
# made `--platform linux/arm64` build an x86-64 binary). The `${TARGETARCH:-amd64}`
# fallback below only covers a plain `docker build` with no platform given.
ARG TARGETARCH
RUN case "${TARGETARCH:-amd64}" in \
      amd64) \
        RUST_TARGET=x86_64-unknown-linux-gnu \
        ELF_MACHINE=3e00 ;; \
      arm64) \
        RUST_TARGET=aarch64-unknown-linux-gnu \
        ELF_MACHINE=b700 \
        export CC_aarch64_unknown_linux_gnu=aarch64-linux-gnu-gcc \
        export CXX_aarch64_unknown_linux_gnu=aarch64-linux-gnu-g++ \
        export AR_aarch64_unknown_linux_gnu=aarch64-linux-gnu-ar \
        export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER=aarch64-linux-gnu-gcc \
        export CMAKE_C_COMPILER=aarch64-linux-gnu-gcc \
        export CMAKE_CXX_COMPILER=aarch64-linux-gnu-g++ ;; \
      *) echo "unsupported TARGETARCH=${TARGETARCH}" >&2; exit 1 ;; \
    esac \
    && rustup target add "${RUST_TARGET}" \
    && cargo build --release -p vrcx-0-host-web --target "${RUST_TARGET}" --locked \
    && install -Dm755 "target/${RUST_TARGET}/release/vrcx-0-web" /out/vrcx-0-web \
    # Fail the build rather than ship a binary the image cannot run: e_machine
    # sits at offset 18 of the ELF header and is two bytes little-endian
    # (3e00 = x86-64, b700 = AArch64).
    && actual="$(od -An -tx1 -j18 -N2 /out/vrcx-0-web | tr -d ' \n')" \
    && if [ "${actual}" != "${ELF_MACHINE}" ]; then \
         echo "built binary is not ${RUST_TARGET}: e_machine=${actual}, expected ${ELF_MACHINE}" >&2; \
         exit 1; \
       fi

# ---------------------------------------------------------------------------
# Stage 3: runtime
#
# The binary is linked against glibc, so it needs a libc, not a static image.
# rustls validates VRChat's certificate against the system root store, hence
# ca-certificates.
# ---------------------------------------------------------------------------
FROM debian:bookworm-slim AS runtime

RUN apt-get update \
    && apt-get install --no-install-recommends -y ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 10001 --create-home --home-dir /data vrcx \
    && chown vrcx:vrcx /data

COPY --from=backend --chmod=755 /out/vrcx-0-web /usr/local/bin/vrcx-0-web
COPY --chmod=755 crates/host-web/docker-entrypoint.sh /usr/local/bin/docker-entrypoint.sh
COPY --from=frontend --chown=vrcx:vrcx /src/dist-web /app/dist-web

ENV VRCX0_WEB_PORT=8790 \
    VRCX0_WEB_ALLOW_LAN=1 \
    VRCX0_WEB_STATIC_DIR=/app/dist-web \
    VRCX0_WEB_TOKEN_FILE=/data/web-token

VOLUME /data
EXPOSE 8790
USER vrcx
WORKDIR /data

# `/api/health` is the one unauthenticated endpoint. The image has no curl, so
# the binary probes itself instead.
HEALTHCHECK --interval=30s --timeout=5s --start-period=20s --retries=3 \
    CMD ["/usr/local/bin/vrcx-0-web", "--healthcheck"]

ENTRYPOINT ["/usr/local/bin/docker-entrypoint.sh"]
CMD ["--data-dir", "/data"]
