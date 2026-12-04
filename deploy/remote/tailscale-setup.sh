#!/usr/bin/env bash
set -euo pipefail

# RustDrive Tailscale Setup for Ubuntu Server 22.04 / 24.04
# Installs Tailscale, runs `tailscale up --ssh` (optional), and configures
# `tailscale serve --bg http://127.0.0.1:8181` for fixed HTTPS access.

TS_HOSTNAME="${TS_HOSTNAME:-nas}"
TS_ENABLE_SSH=1
TS_AUTHKEY="${TS_AUTHKEY:-}"
UPSTREAM_PORT="${UPSTREAM_PORT:-8181}"

usage() {
  cat <<'EOF'
Usage: sudo ./tailscale-setup.sh [OPTIONS]

Options:
  --hostname <name>   Tailscale MagicDNS hostname (default: nas).
  --ssh               Enable Tailscale SSH (`tailscale up --ssh`, default).
  --no-ssh            Do not enable Tailscale SSH.
  --authkey <key>     Optional Tailscale auth key for unattended login.
  --port <port>       Local RustDrive HTTP port to proxy (default: 8181).
  -h, --help          Show this help message.
EOF
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --hostname)
      TS_HOSTNAME="${2:?Missing value for --hostname}"
      shift 2
      ;;
    --ssh)
      TS_ENABLE_SSH=1
      shift
      ;;
    --no-ssh)
      TS_ENABLE_SSH=0
      shift
      ;;
    --authkey)
      TS_AUTHKEY="${2:?Missing value for --authkey}"
      shift 2
      ;;
    --port)
      UPSTREAM_PORT="${2:?Missing value for --port}"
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

if [[ "${EUID}" -ne 0 ]]; then
  echo "ERROR: This script must be run as root (use sudo)." >&2
  exit 1
fi

install_tailscale() {
  if command -v tailscale >/dev/null 2>&1; then
    echo "Tailscale is already installed: $(tailscale version | head -n 1)"
    return 0
  fi

  local codename=""
  if [[ -r /etc/os-release ]]; then
    # shellcheck disable=SC1091
    . /etc/os-release
    codename="${VERSION_CODENAME:-}"
  fi

  if [[ -z "$codename" ]]; then
    codename="$(lsb_release -cs 2>/dev/null || echo "jammy")"
  fi

  echo "Installing Tailscale repository for Ubuntu (${codename})..."
  apt-get update -qq
  DEBIAN_FRONTEND=noninteractive apt-get install -y -qq curl gnupg ca-certificates

  mkdir -p --mode=0755 /usr/share/keyrings
  curl -fsSL "https://pkgs.tailscale.com/stable/ubuntu/${codename}.noarmor.gpg" \
    | tee /usr/share/keyrings/tailscale-archive-keyring.gpg >/dev/null
  curl -fsSL "https://pkgs.tailscale.com/stable/ubuntu/${codename}.tailscale-keyring.list" \
    | tee /etc/apt/sources.list.d/tailscale.list >/dev/null

  apt-get update -qq
  DEBIAN_FRONTEND=noninteractive apt-get install -y -qq tailscale
}

install_tailscale
systemctl enable --now tailscaled

UP_ARGS=(--hostname="$TS_HOSTNAME")
if [[ "$TS_ENABLE_SSH" -eq 1 ]]; then
  UP_ARGS+=(--ssh)
fi
if [[ -n "$TS_AUTHKEY" ]]; then
  UP_ARGS+=(--authkey="$TS_AUTHKEY")
fi

echo "Bringing up Tailscale (${UP_ARGS[*]})..."
tailscale up "${UP_ARGS[@]}"

echo "Configuring tailscale serve -> http://127.0.0.1:${UPSTREAM_PORT}..."
tailscale serve --bg "http://127.0.0.1:${UPSTREAM_PORT}"

echo
echo "=== Tailscale Setup Complete ==="
tailscale status
echo
tailscale serve status || true
TS_DNS="$(tailscale status --json 2>/dev/null | python3 -c 'import json,sys; d=json.load(sys.stdin); print(d.get("Self",{}).get("DNSName","").rstrip("."))' 2>/dev/null || true)"
if [[ -n "$TS_DNS" ]]; then
  echo "HTTPS URL: https://${TS_DNS}"
  echo "Note: Ensure HTTPS Certificates are enabled in Tailscale Admin -> DNS."
fi
