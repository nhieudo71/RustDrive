#!/usr/bin/env bash
set -euo pipefail

# RustDrive UFW Firewall Setup
# Allows SSH (22/tcp) ONLY from the local LAN subnet and tailscale0 interface.
# Denies all public/Internet SSH access.

LAN_CIDR="${LAN_CIDR:-}"
APP_PORT="${APP_PORT:-8080}"
ASSUME_YES=0

usage() {
  cat <<'EOF'
Usage: sudo ./ufw-setup.sh [OPTIONS]

Options:
  --lan-cidr <CIDR>   Explicit LAN IPv4 CIDR (e.g. 192.168.1.0/24). Auto-detected if omitted.
  --app-port <PORT>   RustDrive HTTP port to allow on LAN & tailscale0 (default: 8080).
  --yes               Non-interactive mode (skip confirmation prompt).
  -h, --help          Show this help message.
EOF
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --lan-cidr)
      LAN_CIDR="${2:?Missing value for --lan-cidr}"
      shift 2
      ;;
    --app-port)
      APP_PORT="${2:?Missing value for --app-port}"
      shift 2
      ;;
    --yes|-y)
      ASSUME_YES=1
      shift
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

if ! command -v ufw >/dev/null 2>&1; then
  echo "Installing ufw..."
  apt-get update -qq
  DEBIAN_FRONTEND=noninteractive apt-get install -y -qq ufw
fi

detect_lan_cidr() {
  local default_iface ip_cidr
  default_iface="$(ip -4 route show default | awk '{for(i=1;i<=NF;i++) if($i=="dev"){print $(i+1); exit}}')"
  if [[ -z "$default_iface" ]]; then
    return 1
  fi
  ip_cidr="$(ip -o -4 addr show dev "$default_iface" scope global | awk '{print $4; exit}')"
  if [[ -z "$ip_cidr" ]]; then
    return 1
  fi

  python3 - "$ip_cidr" <<'PY'
import ipaddress, sys
iface = ipaddress.IPv4Interface(sys.argv[1])
print(str(iface.network))
PY
}

if [[ -z "$LAN_CIDR" ]]; then
  if LAN_CIDR="$(detect_lan_cidr)"; then
    echo "Detected LAN subnet: $LAN_CIDR"
  else
    echo "WARNING: Could not auto-detect LAN subnet; falling back to RFC1918 192.168.0.0/16." >&2
    LAN_CIDR="192.168.0.0/16"
  fi
fi

# Validate CIDR format
python3 - "$LAN_CIDR" <<'PY'
import ipaddress, sys
ipaddress.IPv4Network(sys.argv[1], strict=False)
PY

echo "Firewall rules to apply:"
echo "  - Default incoming: DENY, Default outgoing: ALLOW"
echo "  - SSH (22/tcp): ALLOW from $LAN_CIDR"
echo "  - SSH (22/tcp): ALLOW on interface tailscale0"
echo "  - RustDrive (${APP_PORT}/tcp): ALLOW from $LAN_CIDR and on interface tailscale0"
echo "  - Public/Internet SSH: DENIED"

if [[ "$ASSUME_YES" -ne 1 ]]; then
  read -r -p "Apply UFW rules now? [y/N] " reply
  if [[ ! "$reply" =~ ^[Yy]$ ]]; then
    echo "Aborted."
    exit 0
  fi
fi

# Remove broad SSH rules that expose port 22 to Anywhere
while read -r rule_num; do
  [[ -n "$rule_num" ]] || continue
  ufw --force delete "$rule_num"
done < <(
  ufw status numbered 2>/dev/null \
    | awk '/\[[[:space:]]*[0-9]+\]/{
        if ($0 ~ /(22\/tcp|OpenSSH)/ && $0 ~ /ALLOW IN/ && $0 ~ /Anywhere/ && $0 !~ /tailscale0/ && $0 !~ /192\.168\.|10\.|172\.(1[6-9]|2[0-9]|3[0-1])\./) {
          gsub(/\[|\]/, "", $1);
          print $1
        }
      }' | sort -rn
)

ufw default deny incoming
ufw default allow outgoing

# SSH only from LAN and Tailscale
ufw allow from "$LAN_CIDR" to any port 22 proto tcp comment "RustDrive SSH LAN"
ufw allow in on tailscale0 to any port 22 proto tcp comment "RustDrive SSH Tailscale"

# RustDrive HTTP/API on LAN and Tailscale (Cloudflare Quick Tunnel connects outbound)
ufw allow from "$LAN_CIDR" to any port "$APP_PORT" proto tcp comment "RustDrive Web LAN"
ufw allow in on tailscale0 to any port "$APP_PORT" proto tcp comment "RustDrive Web Tailscale"

ufw --force enable
ufw status verbose
