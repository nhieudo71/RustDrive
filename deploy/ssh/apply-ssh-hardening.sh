#!/usr/bin/env bash
set -euo pipefail

# Idempotent SSH Hardening Installer for RustDrive
# Verifies at least one ssh-ed25519 public key is present BEFORE disabling password login.

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
SSHD_TEMPLATE="${SCRIPT_DIR}/sshd-rustdrive.conf"
F2B_TEMPLATE="${SCRIPT_DIR}/fail2ban-jail.local"
UFW_SCRIPT="${SCRIPT_DIR}/ufw-setup.sh"

TARGET_USERS="${SSH_USERS:-}"
LAN_CIDR="${LAN_CIDR:-}"
APP_PORT="${APP_PORT:-8181}"
SKIP_UFW=0
ASSUME_YES=0

usage() {
  cat <<'EOF'
Usage: sudo ./apply-ssh-hardening.sh [OPTIONS]

Options:
  --user <user[,user2]>  Allowed SSH user(s). Defaults to SUDO_USER.
  --lan-cidr <CIDR>      LAN subnet passed to ufw-setup.sh.
  --app-port <PORT>      RustDrive HTTP port for ufw-setup.sh (default: 8181).
  --skip-ufw             Skip configuring UFW firewall rules.
  --yes                  Non-interactive mode.
  -h, --help             Show this help message.
EOF
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --user)
      TARGET_USERS="${2:?Missing value for --user}"
      shift 2
      ;;
    --lan-cidr)
      LAN_CIDR="${2:?Missing value for --lan-cidr}"
      shift 2
      ;;
    --app-port)
      APP_PORT="${2:?Missing value for --app-port}"
      shift 2
      ;;
    --skip-ufw)
      SKIP_UFW=1
      shift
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

if [[ -z "$TARGET_USERS" ]]; then
  if [[ -n "${SUDO_USER:-}" && "${SUDO_USER}" != "root" ]]; then
    TARGET_USERS="${SUDO_USER}"
  elif [[ "$ASSUME_YES" -eq 0 ]]; then
    read -r -p "Enter Ubuntu username to allow for SSH: " TARGET_USERS
  fi
fi

if [[ -z "$TARGET_USERS" ]]; then
  echo "ERROR: No non-root SSH user specified. Pass --user <username>." >&2
  exit 1
fi

# Normalize comma-separated list into space-separated list
ALLOW_USERS_LIST=()
IFS=',' read -ra RAW_USERS <<< "$TARGET_USERS"
for u in "${RAW_USERS[@]}"; do
  u="${u// /}"
  [[ -n "$u" ]] || continue
  if [[ "$u" == "root" ]]; then
    echo "ERROR: Refusing to add 'root' to AllowUsers (PermitRootLogin is disabled)." >&2
    exit 1
  fi
  if ! id "$u" >/dev/null 2>&1; then
    echo "ERROR: System user '$u' does not exist." >&2
    exit 1
  fi
  ALLOW_USERS_LIST+=("$u")
done

if [[ "${#ALLOW_USERS_LIST[@]}" -eq 0 ]]; then
  echo "ERROR: No valid SSH users provided." >&2
  exit 1
fi

# LOCKOUT GUARD: Verify at least one ssh-ed25519 key exists in authorized_keys
ED25519_REGEX='^[[:space:]]*ssh-ed25519[[:space:]]+AAAA[A-Za-z0-9+/=]+'
FOUND_VALID_KEY=0
for u in "${ALLOW_USERS_LIST[@]}"; do
  home_dir="$(getent passwd "$u" | cut -d: -f6)"
  auth_keys="${home_dir}/.ssh/authorized_keys"
  if [[ -f "$auth_keys" ]] && grep -Eq "$ED25519_REGEX" "$auth_keys"; then
    echo "Verified ssh-ed25519 key for user '$u' in $auth_keys"
    FOUND_VALID_KEY=1
    # Fix restrictive permissions required by OpenSSH StrictModes
    chmod 700 "${home_dir}/.ssh"
    chmod 600 "$auth_keys"
    chown -R "${u}:${u}" "${home_dir}/.ssh"
  else
    echo "WARNING: No ssh-ed25519 key found in $auth_keys for user '$u'." >&2
  fi
done

if [[ "$FOUND_VALID_KEY" -eq 0 ]]; then
  cat >&2 <<'EOF'
ABORTED: No valid ssh-ed25519 public key was found in authorized_keys!
Disabling PasswordAuthentication now would lock you out of the server.

Add an ed25519 key first (for example using tools/windows/setup-ssh.ps1 or ssh-copy-id),
verify key-based login works, and then re-run apply-ssh-hardening.sh.
EOF
  exit 1
fi

# Install OpenSSH server & fail2ban if needed
PACKAGES=()
command -v sshd >/dev/null 2>&1 || PACKAGES+=(openssh-server)
command -v fail2ban-client >/dev/null 2>&1 || PACKAGES+=(fail2ban python3-systemd)
if [[ "${#PACKAGES[@]}" -gt 0 ]]; then
  echo "Installing required packages: ${PACKAGES[*]}"
  apt-get update -qq
  DEBIAN_FRONTEND=noninteractive apt-get install -y -qq "${PACKAGES[@]}"
fi

mkdir -p /etc/ssh/sshd_config.d
DEST_SSHD="/etc/ssh/sshd_config.d/00-rustdrive.conf"
if [[ -f "$DEST_SSHD" ]]; then
  cp -a "$DEST_SSHD" "${DEST_SSHD}.bak.$(date +%Y%m%d%H%M%S)"
fi

ALLOW_USERS_STR="${ALLOW_USERS_LIST[*]}"
sed "s|^AllowUsers .*|AllowUsers ${ALLOW_USERS_STR}|" "$SSHD_TEMPLATE" > "${DEST_SSHD}.tmp"
chmod 644 "${DEST_SSHD}.tmp"
mv -f "${DEST_SSHD}.tmp" "$DEST_SSHD"

# Remove legacy 99-rustdrive.conf if previously installed
rm -f /etc/ssh/sshd_config.d/99-rustdrive.conf

# Validate sshd config before reloading
sshd -t

# Verify effective runtime directives
EFFECTIVE_CFG="$(sshd -T)"
for expected in "passwordauthentication no" "kbdinteractiveauthentication no" "permitrootlogin no" "pubkeyauthentication yes"; do
  if ! grep -qx "$expected" <<< "$EFFECTIVE_CFG"; then
    echo "ERROR: Effective sshd config did not match '$expected'. Check /etc/ssh/sshd_config* overrides." >&2
    exit 1
  fi
done

if systemctl list-unit-files | grep -q '^ssh\.service'; then
  systemctl enable --now ssh.service
  systemctl reload ssh.service
elif systemctl list-unit-files | grep -q '^sshd\.service'; then
  systemctl enable --now sshd.service
  systemctl reload sshd.service
fi
echo "OpenSSH hardened and reloaded (AllowUsers: ${ALLOW_USERS_STR})."

# Configure fail2ban
mkdir -p /etc/fail2ban/jail.d
cp -f "$F2B_TEMPLATE" /etc/fail2ban/jail.d/rustdrive-sshd.local
chmod 644 /etc/fail2ban/jail.d/rustdrive-sshd.local
systemctl enable --now fail2ban
systemctl restart fail2ban
fail2ban-client status sshd || true

# Configure UFW
if [[ "$SKIP_UFW" -eq 0 ]]; then
  UFW_ARGS=(--app-port "$APP_PORT")
  [[ -n "$LAN_CIDR" ]] && UFW_ARGS+=(--lan-cidr "$LAN_CIDR")
  [[ "$ASSUME_YES" -eq 1 ]] && UFW_ARGS+=(--yes)
  bash "$UFW_SCRIPT" "${UFW_ARGS[@]}"
fi

echo "SSH hardening completed successfully."
