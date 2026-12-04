#!/usr/bin/env bash
set -euo pipefail

# RustDrive One-Command Installer for Ubuntu Server 22.04 / 24.04 (x86_64)
# Configures tiered SSD/HDD paths, systemd services, SHA-256 verified downloads,
# and optional Tailscale, Cloudflare Quick Tunnel, SSH hardening, Laptop 24/7, and DB backup cron.

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/.." 2>/dev/null && pwd || echo "")"

RUSTDRIVE_VERSION="${RUSTDRIVE_VERSION:-latest}"
BINARY_PATH="${BINARY_PATH:-}"
DEB_PATH="${DEB_PATH:-}"
USE_DEB="${USE_DEB:-0}"
GITHUB_REPO="${GITHUB_REPO:-rustdrive/rustdrive}"
HDD_MOUNT="${HDD_MOUNT:-/mnt/data}"
APP_PORT="${APP_PORT:-8181}"
CLOUDFLARED_SHA256="${CLOUDFLARED_SHA256:-}"
ASSUME_YES=0

WITH_TAILSCALE=""
WITH_QUICK_TUNNEL=""
WITH_SSH_HARDENING=""
WITH_LAPTOP_24X7=""
WITH_BACKUP_CRON=""

usage() {
  cat <<'EOF'
Usage: sudo ./install.sh [OPTIONS]

Options:
  --binary <path>          Install from a local prebuilt rustdrive binary.
  --deb <path>             Install from a local prebuilt .deb package.
  --use-deb                Download and verify release .deb instead of raw binary.
  --version <tag>          GitHub release tag to download (default: latest).
  --hdd-mount <path>       HDD mountpoint for blobs & backups (default: /mnt/data).
  --port <port>            HTTP bind port (default: 8181).
  --with-tailscale         Enable Tailscale setup without prompting.
  --without-tailscale      Skip Tailscale setup.
  --with-quick-tunnel      Enable Cloudflare Quick Tunnel without prompting.
  --without-quick-tunnel   Skip Cloudflare Quick Tunnel.
  --with-ssh-hardening     Run SSH hardening (requires ed25519 key in authorized_keys).
  --without-ssh-hardening  Skip SSH hardening.
  --with-laptop-24x7       Apply 24/7 laptop config (lid ignore, consoleblank, hdparm, battery guard).
  --without-laptop-24x7    Skip 24/7 laptop config.
  --with-backup-cron       Install daily 03:30 SQLite backup cron job.
  --without-backup-cron    Skip backup cron job.
  --yes                    Non-interactive mode (defaults unselected optional steps to skip).
  -h, --help               Show this help message.
EOF
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --binary) BINARY_PATH="${2:?Missing --binary}"; shift 2 ;;
    --deb) DEB_PATH="${2:?Missing --deb}"; shift 2 ;;
    --use-deb) USE_DEB=1; shift ;;
    --version) RUSTDRIVE_VERSION="${2:?Missing --version}"; shift 2 ;;
    --hdd-mount) HDD_MOUNT="${2:?Missing --hdd-mount}"; shift 2 ;;
    --port) APP_PORT="${2:?Missing --port}"; shift 2 ;;
    --with-tailscale) WITH_TAILSCALE=1; shift ;;
    --without-tailscale) WITH_TAILSCALE=0; shift ;;
    --with-quick-tunnel) WITH_QUICK_TUNNEL=1; shift ;;
    --without-quick-tunnel) WITH_QUICK_TUNNEL=0; shift ;;
    --with-ssh-hardening) WITH_SSH_HARDENING=1; shift ;;
    --without-ssh-hardening) WITH_SSH_HARDENING=0; shift ;;
    --with-laptop-24x7) WITH_LAPTOP_24X7=1; shift ;;
    --without-laptop-24x7) WITH_LAPTOP_24X7=0; shift ;;
    --with-backup-cron) WITH_BACKUP_CRON=1; shift ;;
    --without-backup-cron) WITH_BACKUP_CRON=0; shift ;;
    --yes|-y) ASSUME_YES=1; shift ;;
    -h|--help) usage; exit 0 ;;
    *) echo "ERROR: Unknown option: $1" >&2; usage >&2; exit 1 ;;
  esac
done

if [[ "${EUID}" -ne 0 ]]; then
  echo "ERROR: Please run as root (e.g. sudo ./deploy/install.sh)." >&2
  exit 1
fi

TMP_WORK_DIR="$(mktemp -d)"
chmod 0700 "$TMP_WORK_DIR"
trap 'rm -rf "$TMP_WORK_DIR"' EXIT

prompt_yn() {
  local current="$1"
  local question="$2"
  local default_ans="${3:-n}"
  if [[ -n "$current" ]]; then
    [[ "$current" == "1" ]]
    return $?
  fi
  if [[ "$ASSUME_YES" -eq 1 ]]; then
    [[ "$default_ans" == "y" ]]
    return $?
  fi
  local prompt_hint="[y/N]"
  [[ "$default_ans" == "y" ]] && prompt_hint="[Y/n]"
  local ans
  read -r -p "${question} ${prompt_hint} " ans
  ans="${ans:-$default_ans}"
  [[ "$ans" =~ ^[Yy]$ ]]
}

verify_release_sha256() {
  local dl_dir="$1"
  local artifact_name="$2"
  local sums_url="$3"
  local sums_file="${dl_dir}/SHA256SUMS.txt"

  echo "Downloading SHA256SUMS.txt from ${sums_url}..."
  curl -fsSL "$sums_url" -o "$sums_file"

  if ! grep -Eq "^[0-9a-fA-F]{64}[[:space:]]+(\*|\./)?${artifact_name}$" "$sums_file"; then
    echo "ERROR: SHA256SUMS.txt does not contain an entry for '${artifact_name}'." >&2
    return 1
  fi

  (cd "$dl_dir" && sha256sum -c --ignore-missing SHA256SUMS.txt)
}

install_cloudflared_verified() {
  local cf_arch="$1"
  if command -v cloudflared >/dev/null 2>&1; then
    echo "cloudflared is already installed: $(cloudflared --version)"
    return 0
  fi

  local deb_name="cloudflared-linux-${cf_arch}.deb"
  local deb_url="https://github.com/cloudflare/cloudflared/releases/latest/download/${deb_name}"
  local deb_dest="${TMP_WORK_DIR}/${deb_name}"
  local expected_sha="${CLOUDFLARED_SHA256}"

  if [[ -z "$expected_sha" ]]; then
    local release_json
    release_json="$(curl -fsSL "https://api.github.com/repos/cloudflare/cloudflared/releases/latest" || true)"
    if [[ -n "$release_json" ]]; then
      expected_sha="$(python3 -c '
import json, re, sys
name = sys.argv[1]
data = json.loads(sys.argv[2])
body = data.get("body") or ""
m = re.search(rf"{re.escape(name)}[^0-9a-fA-F]*([0-9a-fA-F]{{64}})", body)
if m:
    print(m.group(1).lower())
' "$deb_name" "$release_json" || true)"
    fi
  fi

  if [[ -n "$expected_sha" ]]; then
    echo "Downloading ${deb_name} and verifying SHA-256 checksum..."
    curl -fsSL "$deb_url" -o "$deb_dest"
    printf '%s  %s\n' "$expected_sha" "$deb_name" > "${TMP_WORK_DIR}/cloudflared.sha256"
    (cd "$TMP_WORK_DIR" && sha256sum -c cloudflared.sha256)
    dpkg -i "$deb_dest"
    return 0
  fi

  # Fallback: Cloudflare's official GPG-signed APT repository
  echo "Installing cloudflared via Cloudflare GPG-signed APT repository..."
  local codename=""
  if [[ -r /etc/os-release ]]; then
    # shellcheck disable=SC1091
    . /etc/os-release
    codename="${VERSION_CODENAME:-}"
  fi
  [[ -z "$codename" ]] && codename="jammy"

  mkdir -p --mode=0755 /usr/share/keyrings
  curl -fsSL https://pkg.cloudflare.com/cloudflare-main.gpg \
    | tee /usr/share/keyrings/cloudflare-main.gpg >/dev/null
  echo "deb [signed-by=/usr/share/keyrings/cloudflare-main.gpg] https://pkg.cloudflare.com/cloudflared any main" \
    | tee /etc/apt/sources.list.d/cloudflared.list >/dev/null
  apt-get update -qq
  DEBIAN_FRONTEND=noninteractive apt-get install -y -qq cloudflared
}

echo "=== RustDrive Ubuntu Server Installer ==="

if [[ -r /etc/os-release ]]; then
  # shellcheck disable=SC1091
  . /etc/os-release
  echo "OS: ${PRETTY_NAME:-Ubuntu}"
fi

ARCH="$(uname -m)"
echo "CPU Arch: ${ARCH}"
if [[ "$ARCH" == "x86_64" ]] && ! grep -qw avx /proc/cpuinfo 2>/dev/null; then
  echo "CPU check: No AVX detected (e.g. Core i7-620M) — using baseline x86-64/SSE4.2 compatible build."
fi

echo "[1/6] Installing OS dependencies..."
apt-get update -qq
DEBIAN_FRONTEND=noninteractive apt-get install -y -qq \
  ca-certificates curl sqlite3 smartmontools python3 rsync

echo "[2/6] Creating rustdrive system user and SSD/HDD tiered directories..."
if ! getent group rustdrive >/dev/null 2>&1; then
  addgroup --system rustdrive
fi
if ! getent passwd rustdrive >/dev/null 2>&1; then
  adduser --system --ingroup rustdrive --no-create-home \
    --home /var/lib/rustdrive --shell /usr/sbin/nologin rustdrive
fi

if ! mountpoint -q "$HDD_MOUNT"; then
  echo "WARNING: ${HDD_MOUNT} is NOT currently a separate mountpoint!" >&2
  echo "         Blobs will reside on the root SSD unless you mount your 320 GB HDD at ${HDD_MOUNT}." >&2
  if [[ "$ASSUME_YES" -eq 0 ]]; then
    read -r -p "Continue anyway and create ${HDD_MOUNT}/blobs? [y/N] " cont
    if [[ ! "$cont" =~ ^[Yy]$ ]]; then
      echo "Aborted. Mount your HDD at ${HDD_MOUNT} (see docs/ops-guide.md) and re-run."
      exit 1
    fi
  fi
fi

install -d -o rustdrive -g rustdrive -m 0750 /var/lib/rustdrive
install -d -o rustdrive -g rustdrive -m 0750 /var/lib/rustdrive/tmp
install -d -o rustdrive -g rustdrive -m 0750 /var/cache/rustdrive
install -d -o rustdrive -g rustdrive -m 0750 /var/cache/rustdrive/thumbs
install -d -o rustdrive -g rustdrive -m 0750 "${HDD_MOUNT}/blobs"
install -d -o rustdrive -g rustdrive -m 0750 "${HDD_MOUNT}/backups"
install -d -o root -g rustdrive -m 0750 /etc/rustdrive

# Restrict /run/rustdrive to root:rustdrive (0750) to block unprivileged symlink attacks;
# /run/rustdrive/tunnel is owned by rustdrive:rustdrive (0750) for cloudflared-quick.
install -m 0644 "${SCRIPT_DIR}/rustdrive-tmpfiles.conf" /etc/tmpfiles.d/rustdrive.conf
if command -v systemd-tmpfiles >/dev/null 2>&1; then
  systemd-tmpfiles --create /etc/tmpfiles.d/rustdrive.conf >/dev/null 2>&1 || true
fi
install -d -o root -g rustdrive -m 0750 /run/rustdrive
install -d -o rustdrive -g rustdrive -m 0750 /run/rustdrive/tunnel

echo "[3/6] Installing rustdrive binary..."
DEB_ARCH="amd64"
[[ "$ARCH" == "aarch64" ]] && DEB_ARCH="arm64"

if [[ -n "$DEB_PATH" && -f "$DEB_PATH" ]]; then
  dpkg -i "$DEB_PATH"
elif [[ -n "$BINARY_PATH" && -f "$BINARY_PATH" ]]; then
  install -m 0755 "$BINARY_PATH" /usr/local/bin/rustdrive
else
  # Check local repo build artifacts first unless --use-deb was requested
  if [[ "$USE_DEB" -eq 0 && -n "$REPO_ROOT" ]]; then
    for candidate in \
      "${REPO_ROOT}/target/x86_64-unknown-linux-musl/release/rustdrive-server" \
      "${REPO_ROOT}/target/release/rustdrive-server" \
      "${REPO_ROOT}/target/release/rustdrive"; do
      if [[ -x "$candidate" ]]; then
        BINARY_PATH="$candidate"
        break
      fi
    done
  fi

  if [[ -n "$BINARY_PATH" && -f "$BINARY_PATH" ]]; then
    install -m 0755 "$BINARY_PATH" /usr/local/bin/rustdrive
  else
    if [[ "$RUSTDRIVE_VERSION" == "latest" ]]; then
      RELEASE_BASE="https://github.com/${GITHUB_REPO}/releases/latest/download"
    else
      RELEASE_BASE="https://github.com/${GITHUB_REPO}/releases/download/${RUSTDRIVE_VERSION}"
    fi
    SUMS_URL="${RELEASE_BASE}/SHA256SUMS.txt"

    if [[ "$USE_DEB" -eq 1 ]]; then
      VER_STRIPPED="${RUSTDRIVE_VERSION#v}"
      if [[ "$RUSTDRIVE_VERSION" == "latest" ]]; then
        ARTIFACT_NAME="rustdrive_latest_${DEB_ARCH}.deb"
      else
        ARTIFACT_NAME="rustdrive_${VER_STRIPPED}_${DEB_ARCH}.deb"
      fi
      DL_PATH="${TMP_WORK_DIR}/${ARTIFACT_NAME}"
      echo "Downloading package from ${RELEASE_BASE}/${ARTIFACT_NAME}..."
      curl -fsSL "${RELEASE_BASE}/${ARTIFACT_NAME}" -o "$DL_PATH"
      verify_release_sha256 "$TMP_WORK_DIR" "$ARTIFACT_NAME" "$SUMS_URL"
      dpkg -i "$DL_PATH"
    else
      ARTIFACT_NAME="rustdrive-linux-${DEB_ARCH}"
      DL_PATH="${TMP_WORK_DIR}/${ARTIFACT_NAME}"
      echo "Downloading binary from ${RELEASE_BASE}/${ARTIFACT_NAME}..."
      curl -fsSL "${RELEASE_BASE}/${ARTIFACT_NAME}" -o "$DL_PATH"
      verify_release_sha256 "$TMP_WORK_DIR" "$ARTIFACT_NAME" "$SUMS_URL"
      install -m 0755 "$DL_PATH" /usr/local/bin/rustdrive
    fi
  fi
fi

echo "[4/6] Writing /etc/rustdrive/rustdrive.toml and systemd units..."
install -m 0644 "${SCRIPT_DIR}/rustdrive.toml.example" /etc/rustdrive/rustdrive.toml.example
if [[ ! -f /etc/rustdrive/rustdrive.toml ]]; then
  NTFY_TOPIC="rustdrive-$(python3 -c 'import secrets; print(secrets.token_hex(12))')"
  python3 - "${SCRIPT_DIR}/rustdrive.toml.example" "/etc/rustdrive/rustdrive.toml" "$HDD_MOUNT" "$APP_PORT" "$NTFY_TOPIC" <<'PY'
import pathlib, re, sys

src, dst, hdd_mount, port, topic = sys.argv[1:]
text = pathlib.Path(src).read_text(encoding="utf-8")
text = re.sub(
    r'^bind_addr\s*=\s*"0\.0\.0\.0:(?:8080|8181)"',
    f'bind_addr = "0.0.0.0:{port}"',
    text,
    count=1,
    flags=re.MULTILINE,
)
text = re.sub(
    r'^blobs_dir\s*=\s*"/mnt/data/blobs"',
    f'blobs_dir = "{hdd_mount}/blobs"',
    text,
    count=1,
    flags=re.MULTILINE,
)
text = re.sub(
    r'^backup_dir\s*=\s*"/mnt/data/backups"',
    f'backup_dir = "{hdd_mount}/backups"',
    text,
    count=1,
    flags=re.MULTILINE,
)
text = re.sub(
    r'^hdd_mount\s*=\s*"/mnt/data"',
    f'hdd_mount = "{hdd_mount}"',
    text,
    count=1,
    flags=re.MULTILINE,
)
text = re.sub(
    r'^ntfy_topic\s*=\s*".*?"',
    f'ntfy_topic = "{topic}"',
    text,
    count=1,
    flags=re.MULTILINE,
)
pathlib.Path(dst).write_text(text, encoding="utf-8")
PY
  chown root:rustdrive /etc/rustdrive/rustdrive.toml
  chmod 0640 /etc/rustdrive/rustdrive.toml
fi

install -m 0755 "${SCRIPT_DIR}/collect-smart.sh" /usr/local/bin/collect-smart.sh
install -m 0755 "${SCRIPT_DIR}/backup-db.sh" /usr/local/bin/rustdrive-backup-db.sh
install -m 0644 "${SCRIPT_DIR}/rustdrive-smart.service" /etc/systemd/system/rustdrive-smart.service
install -m 0644 "${SCRIPT_DIR}/rustdrive-smart.timer" /etc/systemd/system/rustdrive-smart.timer

sed -e "s|/mnt/data/blobs|${HDD_MOUNT}/blobs|g" \
    -e "s|0.0.0.0:8181|0.0.0.0:${APP_PORT}|g" \
    "${SCRIPT_DIR}/rustdrive.service" > /etc/systemd/system/rustdrive.service
chmod 0644 /etc/systemd/system/rustdrive.service

systemctl daemon-reload
systemctl enable --now rustdrive-smart.timer
systemctl start rustdrive-smart.service || true
systemctl enable --now rustdrive.service

echo "[5/6] Optional integrations..."
if prompt_yn "$WITH_TAILSCALE" "Install and configure Tailscale (fixed HTTPS + Tailscale SSH)?" "y"; then
  bash "${SCRIPT_DIR}/remote/tailscale-setup.sh" --port "$APP_PORT"
fi

if prompt_yn "$WITH_QUICK_TUNNEL" "Install and enable Cloudflare Quick Tunnel (*.trycloudflare.com)?" "y"; then
  install_cloudflared_verified "$DEB_ARCH"
  install -m 0755 "${SCRIPT_DIR}/remote/cloudflared-quick-wrapper.sh" /usr/local/bin/cloudflared-quick-wrapper.sh
  sed "s|http://127.0.0.1:8181|http://127.0.0.1:${APP_PORT}|g" \
    "${SCRIPT_DIR}/remote/cloudflared-quick.service" > /etc/systemd/system/cloudflared-quick.service
  chmod 0644 /etc/systemd/system/cloudflared-quick.service
  systemctl daemon-reload
  systemctl enable --now cloudflared-quick.service
fi

if prompt_yn "$WITH_SSH_HARDENING" "Apply OpenSSH hardening + UFW + fail2ban (requires ed25519 key already installed)?" "n"; then
  SSH_ARGS=(--app-port "$APP_PORT")
  [[ "$ASSUME_YES" -eq 1 ]] && SSH_ARGS+=(--yes)
  bash "${SCRIPT_DIR}/ssh/apply-ssh-hardening.sh" "${SSH_ARGS[@]}" || \
    echo "WARNING: SSH hardening aborted or incomplete; install your ed25519 key first and re-run deploy/ssh/apply-ssh-hardening.sh." >&2
fi

if prompt_yn "$WITH_LAPTOP_24X7" "Apply 24/7 Laptop config (lid ignore, consoleblank=60, hdparm spindown, battery < 15% guard)?" "y"; then
  bash "${SCRIPT_DIR}/laptop/apply-laptop-24x7.sh" --hdd-mount "$HDD_MOUNT"
fi

if prompt_yn "$WITH_BACKUP_CRON" "Install daily 03:30 SQLite backup cron job (/etc/cron.d/rustdrive-backup)?" "y"; then
  cat > /etc/cron.d/rustdrive-backup <<EOF
SHELL=/bin/bash
PATH=/usr/local/sbin:/usr/local/bin:/sbin:/bin:/usr/sbin:/usr/bin
30 3 * * * root /usr/local/bin/rustdrive-backup-db.sh --backup-dir ${HDD_MOUNT}/backups --blobs-dir ${HDD_MOUNT}/blobs >/var/log/rustdrive-backup.log 2>&1
EOF
  chmod 0644 /etc/cron.d/rustdrive-backup
fi

echo "[6/6] Installation summary"
LAN_IP="$(hostname -I 2>/dev/null | awk '{print $1}' || echo '127.0.0.1')"
NTFY_CFG="$(grep -E '^ntfy_topic\s*=' /etc/rustdrive/rustdrive.toml | cut -d'"' -f2 || true)"
QT_URL="$(cat /run/rustdrive/tunnel/quick-tunnel-url 2>/dev/null || echo 'pending (check: cat /run/rustdrive/tunnel/quick-tunnel-url)')"

echo "----------------------------------------------------------------"
echo "RustDrive is installed!"
echo "  LAN Web UI : http://${LAN_IP}:${APP_PORT}"
echo "  Quick Tunnel: ${QT_URL}"
echo "  ntfy Topic : ${NTFY_TOPIC:-$NTFY_CFG}"
echo "  Config     : /etc/rustdrive/rustdrive.toml"
echo "  SSD DB/Tmp : /var/lib/rustdrive"
echo "  HDD Blobs  : ${HDD_MOUNT}/blobs"
echo "  Health     : curl -s http://127.0.0.1:${APP_PORT}/health"
echo "----------------------------------------------------------------"
