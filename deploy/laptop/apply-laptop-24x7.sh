#!/usr/bin/env bash
set -euo pipefail

# Idempotent 24/7 Laptop Configuration Installer for RustDrive
# Configures:
#   1. systemd-logind lid-close ignore (never sleep when lid closed)
#   2. GRUB consoleblank=60 (turn off display after 60s)
#   3. hdparm -S 120 -B 127 for the 320 GB HDD backing /mnt/data
#   4. rustdrive-battery-guard.timer (clean poweroff if AC offline & battery < 15%)

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

HDD_DEVICE="${HDD_DEVICE:-}"
HDD_MOUNT="${HDD_MOUNT:-/mnt/data}"
SPINDOWN_TIME="${SPINDOWN_TIME:-120}"
APM_LEVEL="${APM_LEVEL:-127}"
SKIP_GRUB=0

usage() {
  cat <<'EOF'
Usage: sudo ./apply-laptop-24x7.sh [OPTIONS]

Options:
  --hdd-device <path>   Explicit /dev/disk/by-id/... or /dev/sdX for the 320 GB HDD.
  --hdd-mount <path>    Mountpoint used to auto-discover HDD (default: /mnt/data).
  --spindown <N>        hdparm -S value (default: 120 = 10 min).
  --apm <N>             hdparm -B value (default: 127).
  --skip-grub           Skip consoleblank=60 GRUB update.
  -h, --help            Show this help message.
EOF
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --hdd-device)
      HDD_DEVICE="${2:?Missing value for --hdd-device}"
      shift 2
      ;;
    --hdd-mount)
      HDD_MOUNT="${2:?Missing value for --hdd-mount}"
      shift 2
      ;;
    --spindown)
      SPINDOWN_TIME="${2:?Missing value for --spindown}"
      shift 2
      ;;
    --apm)
      APM_LEVEL="${2:?Missing value for --apm}"
      shift 2
      ;;
    --skip-grub)
      SKIP_GRUB=1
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

# 1. systemd-logind lid switch ignore
echo "[1/4] Configuring systemd-logind (ignore lid switch)..."
mkdir -p /etc/systemd/logind.conf.d
install -m 0644 "${SCRIPT_DIR}/logind-lid.conf" /etc/systemd/logind.conf.d/rustdrive-lid.conf
systemctl reload-or-restart systemd-logind || true

# 2. GRUB consoleblank=60
if [[ "$SKIP_GRUB" -eq 0 ]]; then
  echo "[2/4] Configuring GRUB consoleblank=60..."
  bash "${SCRIPT_DIR}/consoleblank-grub.sh"
else
  echo "[2/4] Skipping GRUB consoleblank update (--skip-grub)."
fi

# 3. hdparm spindown for HDD
echo "[3/4] Configuring hdparm spindown for HDD..."
if ! command -v hdparm >/dev/null 2>&1; then
  apt-get update -qq
  DEBIAN_FRONTEND=noninteractive apt-get install -y -qq hdparm
fi

resolve_hdd_by_id() {
  local dev="$1"
  local real_dev
  real_dev="$(readlink -f "$dev")"
  for id_path in /dev/disk/by-id/*; do
    [[ -e "$id_path" ]] || continue
    [[ "$id_path" == *-part* ]] && continue
    if [[ "$(readlink -f "$id_path")" == "$real_dev" ]]; then
      echo "$id_path"
      return 0
    fi
  done
  echo "$real_dev"
}

if [[ -z "$HDD_DEVICE" ]] && mountpoint -q "$HDD_MOUNT"; then
  PART_SRC="$(findmnt -n -o SOURCE "$HDD_MOUNT" || true)"
  if [[ -n "$PART_SRC" && -b "$PART_SRC" ]]; then
    PARENT_NAME="$(lsblk -no PKNAME "$PART_SRC" 2>/dev/null | head -n 1 || true)"
    ROOT_SRC="$(findmnt -n -o SOURCE / || true)"
    ROOT_PARENT="$(lsblk -no PKNAME "$ROOT_SRC" 2>/dev/null | head -n 1 || true)"
    if [[ -n "$PARENT_NAME" && "$PARENT_NAME" != "$ROOT_PARENT" ]]; then
      HDD_DEVICE="$(resolve_hdd_by_id "/dev/${PARENT_NAME}")"
    fi
  fi
fi

if [[ -n "$HDD_DEVICE" && -b "$HDD_DEVICE" ]]; then
  echo "Applying hdparm -S ${SPINDOWN_TIME} -B ${APM_LEVEL} to ${HDD_DEVICE}..."
  hdparm -B "$APM_LEVEL" -S "$SPINDOWN_TIME" "$HDD_DEVICE" || echo "WARNING: hdparm failed on $HDD_DEVICE (VM/USB bridge?)." >&2

  HDPARM_CONF="/etc/hdparm.conf"
  touch "$HDPARM_CONF"
  python3 - "$HDPARM_CONF" "$HDD_DEVICE" "$APM_LEVEL" "$SPINDOWN_TIME" <<'PY'
import pathlib, re, sys

conf_path = pathlib.Path(sys.argv[1])
dev, apm, spindown = sys.argv[2], sys.argv[3], sys.argv[4]
begin = "# >>> RustDrive HDD spindown >>>"
end = "# <<< RustDrive HDD spindown <<<"
block = (
    f"{begin}\n"
    f"{dev} {{\n"
    f"    apm = {apm}\n"
    f"    spindown_time = {spindown}\n"
    f"}}\n"
    f"{end}"
)
text = conf_path.read_text(encoding="utf-8") if conf_path.exists() else ""
pattern = re.compile(r"# >>> RustDrive HDD spindown >>>.*?# <<< RustDrive HDD spindown <<<", re.DOTALL)
if pattern.search(text):
    updated = pattern.sub(block, text)
else:
    sep = "" if not text.strip() else "\n\n"
    updated = text.rstrip() + sep + block + "\n"
conf_path.write_text(updated, encoding="utf-8")
PY
else
  echo "WARNING: No separate HDD device detected for ${HDD_MOUNT}. Skipping hdparm configuration." >&2
  echo "         You can re-run later with: sudo $0 --hdd-device /dev/disk/by-id/<your-hdd>" >&2
fi

# 4. Battery guard timer
echo "[4/4] Installing rustdrive-battery-guard.timer..."
install -m 0755 "${SCRIPT_DIR}/battery-guard.sh" /usr/local/bin/rustdrive-battery-guard.sh
install -m 0644 "${SCRIPT_DIR}/rustdrive-battery-guard.service" /etc/systemd/system/rustdrive-battery-guard.service
install -m 0644 "${SCRIPT_DIR}/rustdrive-battery-guard.timer" /etc/systemd/system/rustdrive-battery-guard.timer
systemctl daemon-reload
systemctl enable --now rustdrive-battery-guard.timer

echo "Laptop 24/7 configuration complete."
