#!/usr/bin/env bash

set -euo pipefail

ARTIFACT_NAME="LANScanner"
APP_ID="lanscanner"

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(cd "${SCRIPT_DIR}/../.." && pwd)"

HOST_ARCH="$(uname -m)"
case "${HOST_ARCH}" in
    x86_64|amd64)
        TARGET_TRIPLE="x86_64-unknown-linux-gnu"
        ARCH_LABEL="x86_64"
        DEB_ARCH="amd64"
        ;;
    aarch64|arm64)
        TARGET_TRIPLE="aarch64-unknown-linux-gnu"
        ARCH_LABEL="arm64"
        DEB_ARCH="arm64"
        ;;
    *)
        printf '[LANScanner][error] Unsupported Linux architecture: %s (expected x86_64 or aarch64)\n' "${HOST_ARCH}" >&2
        exit 1
        ;;
esac

BUILD_TOOLS_ROOT="${PROJECT_ROOT}/.build-tools/linux-${ARCH_LABEL}"
LOCAL_TOOLS_ROOT="${BUILD_TOOLS_ROOT}/local-tools"
DOWNLOADS_DIR="${LOCAL_TOOLS_ROOT}/downloads"
LOCAL_CARGO_HOME="${LOCAL_TOOLS_ROOT}/cargo"
LOCAL_RUSTUP_HOME="${LOCAL_TOOLS_ROOT}/rustup"
BUILD_ROOT="${BUILD_TOOLS_ROOT}/build"
CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-${BUILD_ROOT}/target}"
RELEASE_DIR="${PROJECT_ROOT}/release/linux"
DEB_ROOT="${BUILD_ROOT}/deb-root"
ARTIFACT_PATH="${CARGO_TARGET_DIR}/${TARGET_TRIPLE}/release/${ARTIFACT_NAME}"
PORTABLE_BIN_NAME="LANScanner-linux-${ARCH_LABEL}"
PORTABLE_BIN_PATH="${RELEASE_DIR}/${PORTABLE_BIN_NAME}"
DEB_NAME="LANScanner-linux-${ARCH_LABEL}.deb"
DEB_PATH="${RELEASE_DIR}/${DEB_NAME}"
DESKTOP_FILE_PATH="${SCRIPT_DIR}/appimage/${APP_ID}.desktop"
ICON_PNG_PATH="${PROJECT_ROOT}/crates/platform/assets/lanscanner_256.png"
BUILD_CARGO_HOME="${CARGO_HOME:-${LOCAL_CARGO_HOME}}"

CLEAN=0
SKIP_DEB=0
CARGO_BIN=""

write_step() {
    printf '[LANScanner] %s\n' "$1"
}

write_warn() {
    printf '[LANScanner][warn] %s\n' "$1" >&2
}

fail() {
    printf '[LANScanner][error] %s\n' "$1" >&2
    exit 1
}

usage() {
    cat <<'EOF'
Usage: ./linux.sh [--clean] [--no-deb] [--help]

Builds LANScanner natively on Linux (x86_64 or aarch64/ARM64) and writes:
  - release/linux/LANScanner-linux-<arch>      (portable single-file binary)
  - release/linux/LANScanner-linux-<arch>.deb  (Ubuntu 22.04 / 24.04+ .deb package)

Options:
  --clean   Remove the Linux build cache and release directory before building.
  --no-deb  Skip .deb packaging and output only the standalone binary.
  --help    Show this help text.
EOF
}

ensure_dir() {
    mkdir -p "$1"
}

require_file() {
    local path="$1"
    local description="$2"

    if [[ ! -f "${path}" ]]; then
        fail "Missing ${description}: ${path}"
    fi
}

download_file() {
    local url="$1"
    local destination="$2"

    if command -v curl >/dev/null 2>&1; then
        curl --fail --location --silent --show-error "$url" -o "$destination"
        return 0
    fi

    if command -v wget >/dev/null 2>&1; then
        wget -qO "$destination" "$url"
        return 0
    fi

    fail "Neither curl nor wget is available."
}

bootstrap_local_rust_toolchain() {
    local installer_path="${DOWNLOADS_DIR}/rustup-init.sh"

    ensure_dir "${DOWNLOADS_DIR}"
    ensure_dir "${LOCAL_CARGO_HOME}"
    ensure_dir "${LOCAL_RUSTUP_HOME}"

    if [[ ! -f "${installer_path}" ]]; then
        write_step "Downloading rustup-init.sh into the project-local tools cache"
        download_file "https://sh.rustup.rs" "${installer_path}"
    fi

    write_step "Installing a project-local Rust toolchain"
    chmod +x "${installer_path}"
    env \
        CARGO_HOME="${LOCAL_CARGO_HOME}" \
        RUSTUP_HOME="${LOCAL_RUSTUP_HOME}" \
        sh "${installer_path}" -y --no-modify-path --profile minimal --default-toolchain stable
}

resolve_cargo() {
    local local_cargo="${LOCAL_CARGO_HOME}/bin/cargo"

    if [[ -x "${local_cargo}" ]]; then
        write_step "Using project-local cargo from ${local_cargo}"
        CARGO_BIN="${local_cargo}"
        export CARGO_HOME="${CARGO_HOME:-${LOCAL_CARGO_HOME}}"
        return 0
    fi

    if command -v cargo >/dev/null 2>&1; then
        local host_cargo
        host_cargo="$(command -v cargo)"
        write_step "Using host cargo from ${host_cargo}"
        CARGO_BIN="${host_cargo}"
        return 0
    fi

    bootstrap_local_rust_toolchain

    if [[ -x "${local_cargo}" ]]; then
        write_step "Using newly bootstrapped project-local cargo from ${local_cargo}"
        CARGO_BIN="${local_cargo}"
        export CARGO_HOME="${CARGO_HOME:-${LOCAL_CARGO_HOME}}"
        return 0
    fi

    fail "cargo is still unavailable after bootstrap."
}

read_workspace_version() {
    local ver
    ver="$(sed -nE 's/^version[[:space:]]*=[[:space:]]*"([^"]+)".*/\1/p' "${PROJECT_ROOT}/Cargo.toml" | head -n 1)"
    if [[ -z "${ver}" ]]; then
        fail "Could not read workspace version from ${PROJECT_ROOT}/Cargo.toml"
    fi
    printf '%s' "${ver}"
}

build_deb_package() {
    if ! command -v dpkg-deb >/dev/null 2>&1; then
        write_warn "dpkg-deb is not installed; skipping .deb packaging."
        return 0
    fi

    local version
    version="$(read_workspace_version)"

    write_step "Packaging ${DEB_NAME} (v${version}, arch=${DEB_ARCH})"
    rm -rf "${DEB_ROOT}"
    ensure_dir "${DEB_ROOT}/DEBIAN"
    ensure_dir "${DEB_ROOT}/usr/bin"
    ensure_dir "${DEB_ROOT}/usr/share/applications"
    ensure_dir "${DEB_ROOT}/usr/share/icons/hicolor/256x256/apps"

    install -m 0755 "${ARTIFACT_PATH}" "${DEB_ROOT}/usr/bin/${ARTIFACT_NAME}"
    install -m 0644 "${DESKTOP_FILE_PATH}" "${DEB_ROOT}/usr/share/applications/${APP_ID}.desktop"
    install -m 0644 "${ICON_PNG_PATH}" "${DEB_ROOT}/usr/share/icons/hicolor/256x256/apps/${APP_ID}.png"

    local installed_size
    installed_size="$(du -sk "${DEB_ROOT}/usr" | awk '{print $1}')"

    cat > "${DEB_ROOT}/DEBIAN/control" <<EOF
Package: lanscanner
Version: ${version}
Section: net
Priority: optional
Architecture: ${DEB_ARCH}
Installed-Size: ${installed_size}
Depends: libgtk-3-0t64 | libgtk-3-0, libwebkit2gtk-4.1-0, libsoup-3.0-0, libjavascriptcoregtk-4.1-0
Maintainer: Warm-H <https://github.com/Warm-H/LANScanner>
Homepage: https://github.com/Warm-H/LANScanner
Description: LAN discovery, SSH credential verifier and remote launcher
 Discover devices on your LAN, verify SSH credentials in parallel, and launch
 terminal, VS Code, VNC, RustDesk or Docker Dev Containers in one click.
EOF

    dpkg-deb --root-owner-group --build "${DEB_ROOT}" "${DEB_PATH}"
}

while [[ $# -gt 0 ]]; do
    case "$1" in
        --clean)
            CLEAN=1
            ;;
        --no-deb)
            SKIP_DEB=1
            ;;
        --help|-h)
            usage
            exit 0
            ;;
        *)
            fail "Unknown argument: $1"
            ;;
    esac
    shift
done

if [[ "$(uname -s)" != "Linux" ]]; then
    fail "tools/build/linux.sh must be run on Linux."
fi

if ! command -v cc >/dev/null 2>&1; then
    fail "A Linux C compiler is required. Install build-essential / gcc and make sure 'cc' is on PATH."
fi

if ! command -v pkg-config >/dev/null 2>&1; then
    write_warn "pkg-config is not installed. GTK/WebKitGTK dependencies may fail to compile."
fi

ensure_dir "${BUILD_TOOLS_ROOT}"
ensure_dir "${DOWNLOADS_DIR}"
ensure_dir "${BUILD_CARGO_HOME}"
ensure_dir "${BUILD_ROOT}"
ensure_dir "${RELEASE_DIR}"
require_file "${DESKTOP_FILE_PATH}" "Linux desktop file"
require_file "${ICON_PNG_PATH}" "256px PNG app icon"

if [[ "${CLEAN}" -eq 1 ]]; then
    write_step "Cleaning project-local Linux build and release directories"
    rm -rf "${BUILD_ROOT}" "${RELEASE_DIR}"
    ensure_dir "${BUILD_ROOT}"
    ensure_dir "${RELEASE_DIR}"
fi

export CARGO_TARGET_DIR
write_step "Host=${HOST_ARCH} Target=${TARGET_TRIPLE}"
write_step "CARGO_TARGET_DIR=${CARGO_TARGET_DIR}"

resolve_cargo

write_step "Building ${ARTIFACT_NAME} for ${TARGET_TRIPLE}"
"${CARGO_BIN}" build \
    --manifest-path "${PROJECT_ROOT}/Cargo.toml" \
    --locked \
    --release \
    --target "${TARGET_TRIPLE}" \
    -p lanscanner-desktop

if [[ ! -f "${ARTIFACT_PATH}" ]]; then
    fail "Expected Linux artifact not found: ${ARTIFACT_PATH}"
fi

write_step "Writing portable binary ${PORTABLE_BIN_PATH}"
install -m 0755 "${ARTIFACT_PATH}" "${PORTABLE_BIN_PATH}"

if [[ "${SKIP_DEB}" -eq 0 ]]; then
    build_deb_package
fi

write_step "Build completed"
printf 'Portable binary: %s\n' "${PORTABLE_BIN_PATH}"
if [[ -f "${DEB_PATH}" ]]; then
    printf 'Debian package:  %s\n' "${DEB_PATH}"
fi
