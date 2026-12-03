#!/usr/bin/env bash
set -euo pipefail

# RustDrive Laptop Battery Guard
# Checks /sys/class/power_supply/AC* (Mains) and BAT* (Battery).
# If AC is offline AND battery capacity is below threshold (default 15%),
# logs a critical warning, stops rustdrive cleanly, syncs disks, and powers off
# to protect SQLite WAL and HDD heads.
# Exits 0 cleanly on VMs/desktops with no power_supply sensors.

POWER_DIR="${POWER_SUPPLY_DIR:-/sys/class/power_supply}"
MIN_PCT="${BATTERY_MIN_PCT:-15}"
DRY_RUN="${DRY_RUN:-0}"

if [[ ! -d "$POWER_DIR" ]]; then
  exit 0
fi

read_trimmed() {
  local f="$1"
  [[ -r "$f" ]] || return 1
  tr -d '[:space:]' < "$f"
}

found_mains=0
any_ac_online=0
found_battery=0
min_bat_pct=""

for entry in "$POWER_DIR"/*; do
  [[ -d "$entry" ]] || continue
  name="$(basename "$entry")"
  ptype="$(read_trimmed "${entry}/type" || true)"

  if [[ "$ptype" == "Mains" || "$name" == AC* || "$name" == ADP* ]]; then
    found_mains=1
    online="$(read_trimmed "${entry}/online" || true)"
    if [[ "$online" == "1" ]]; then
      any_ac_online=1
    fi
  elif [[ "$ptype" == "Battery" || "$name" == BAT* ]]; then
    cap="$(read_trimmed "${entry}/capacity" || true)"
    if [[ "$cap" =~ ^[0-9]+$ ]]; then
      found_battery=1
      if [[ -z "$min_bat_pct" || "$cap" -lt "$min_bat_pct" ]]; then
        min_bat_pct="$cap"
      fi
    fi
  fi
done

# Nothing to guard on desktops/VMs without battery/AC
if [[ "$found_mains" -eq 0 || "$found_battery" -eq 0 || -z "$min_bat_pct" ]]; then
  exit 0
fi

# AC power is connected
if [[ "$any_ac_online" -eq 1 ]]; then
  exit 0
fi

if [[ "$min_bat_pct" -lt "$MIN_PCT" ]]; then
  msg="CRITICAL: AC power offline and battery at ${min_bat_pct}% (< ${MIN_PCT}%). Initiating clean RustDrive shutdown to protect SQLite WAL and HDD."
  logger -t rustdrive-battery-guard -p user.crit "$msg" || true
  echo "$msg" >&2

  if [[ "$DRY_RUN" -eq 1 ]]; then
    echo "[DRY_RUN] Would stop rustdrive.service, run sync, and execute systemctl poweroff."
    exit 0
  fi

  # Best-effort ntfy final alert if configured
  if [[ -n "${RUSTDRIVE_NTFY_URL:-}" ]]; then
    curl -fsS --max-time 3 -X POST \
      -H "Title: RustDrive Emergency Shutdown" \
      -H "Priority: urgent" \
      -d "$msg" \
      "$RUSTDRIVE_NTFY_URL" >/dev/null 2>&1 || true
  fi

  if command -v systemctl >/dev/null 2>&1; then
    systemctl stop rustdrive.service >/dev/null 2>&1 || true
  fi
  sync
  systemctl poweroff
fi
