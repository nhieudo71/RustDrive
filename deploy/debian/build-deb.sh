#!/usr/bin/env bash
set -euo pipefail

# Build a .deb package for RustDrive (x86_64 musl / non-AVX by default)

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
DEPLOY_DIR="$(cd "${SCRIPT_DIR}/.." && pwd)"
REPO_ROOT="$(cd "${DEPLOY_DIR}/.." && pwd)"

VERSION="${VERSION:-1.0.0}"
ARCH="${ARCH:-amd64}"
TARGET="${TARGET:-x86_64-unknown-linux-musl}"
BIN_PATH="${BIN_PATH:-}"
OUT_DIR="${OUT_DIR:-${REPO_ROOT}/dist}"

usage() {
  cat <<'EOF'
Usage: ./build-deb.sh [OPTIONS]

Options:
  --version <ver>     Package version (default: 1.0.0).
  --arch <arch>       Debian architecture: amd64 or arm64 (default: amd64).
  --target <triple>   Rust target triple (default: x86_64-unknown-linux-musl).
  --bin <path>        Pre-built rustdrive binary path (skips cargo build).
  --out-dir <dir>     Output directory for .deb (default: ./dist).
  -h, --help          Show this help message.
EOF
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --version)
      VERSION="${2:?Missing value for --version}"
      shift 2
      ;;
    --arch)
      ARCH="${2:?Missing value for --arch}"
      shift 2
      ;;
    --target)
      TARGET="${2:?Missing value for --target}"
      shift 2
      ;;
    --bin)
      BIN_PATH="${2:?Missing value for --bin}"
      shift 2
      ;;
    --out-dir)
      OUT_DIR="${2:?Missing value for --out-dir}"
      shift 2
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    *)
      echo "ERROR: Unknown option: $1" >&2
      usage >&2
      exit 1
      ;;
  esac
done

if ! command -v dpkg-deb >/dev/null 2>&1; then
  echo "ERROR: dpkg-deb is required to build .deb packages (install dpkg)." >&2
  exit 1
fi

if [[ -z "$BIN_PATH" ]]; then
  echo "[1/3] Building Web UI and RustDrive release binary (${TARGET})..."
  if [[ -f "${REPO_ROOT}/web/package.json" ]]; then
    (cd "${REPO_ROOT}/web" && npm ci && npm run build)
  fi
  (cd "${REPO_ROOT}" && cargo build --release --locked --target "${TARGET}" --bin rustdrive-server)
  BIN_PATH="${REPO_ROOT}/target/${TARGET}/release/rustdrive-server"
fi

if [[ ! -f "$BIN_PATH" ]]; then
  echo "ERROR: Binary not found at ${BIN_PATH}" >&2
  exit 1
fi

WORK_DIR="$(mktemp -d)"
trap 'rm -rf "$WORK_DIR"' EXIT

PKG_ROOT="${WORK_DIR}/rustdrive_${VERSION}_${ARCH}"
mkdir -p \
  "${PKG_ROOT}/DEBIAN" \
  "${PKG_ROOT}/usr/local/bin" \
  "${PKG_ROOT}/etc/rustdrive" \
  "${PKG_ROOT}/etc/tmpfiles.d" \
  "${PKG_ROOT}/etc/systemd/system"

echo "[2/3] Staging package files..."
install -m 0755 "$BIN_PATH" "${PKG_ROOT}/usr/local/bin/rustdrive"
if command -v strip >/dev/null 2>&1; then
  strip "${PKG_ROOT}/usr/local/bin/rustdrive" || true
fi

install -m 0755 "${DEPLOY_DIR}/collect-smart.sh" "${PKG_ROOT}/usr/local/bin/collect-smart.sh"
install -m 0755 "${DEPLOY_DIR}/backup-db.sh" "${PKG_ROOT}/usr/local/bin/rustdrive-backup-db.sh"
install -m 0644 "${DEPLOY_DIR}/rustdrive.toml.example" "${PKG_ROOT}/etc/rustdrive/rustdrive.toml.example"
install -m 0644 "${DEPLOY_DIR}/rustdrive-tmpfiles.conf" "${PKG_ROOT}/etc/tmpfiles.d/rustdrive.conf"
install -m 0644 "${DEPLOY_DIR}/rustdrive.service" "${PKG_ROOT}/etc/systemd/system/rustdrive.service"
install -m 0644 "${DEPLOY_DIR}/rustdrive-smart.service" "${PKG_ROOT}/etc/systemd/system/rustdrive-smart.service"
install -m 0644 "${DEPLOY_DIR}/rustdrive-smart.timer" "${PKG_ROOT}/etc/systemd/system/rustdrive-smart.timer"

sed -e "s|^Version: .*|Version: ${VERSION}|" \
    -e "s|^Architecture: .*|Architecture: ${ARCH}|" \
    "${SCRIPT_DIR}/control" > "${PKG_ROOT}/DEBIAN/control"
install -m 0755 "${SCRIPT_DIR}/postinst" "${PKG_ROOT}/DEBIAN/postinst"
install -m 0755 "${SCRIPT_DIR}/prerm" "${PKG_ROOT}/DEBIAN/prerm"

mkdir -p "$OUT_DIR"
DEB_OUT="${OUT_DIR}/rustdrive_${VERSION}_${ARCH}.deb"

echo "[3/3] Building ${DEB_OUT}..."
dpkg-deb --build --root-owner-group "$PKG_ROOT" "$DEB_OUT"
ls -lh "$DEB_OUT"
