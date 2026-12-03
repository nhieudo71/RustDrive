#!/usr/bin/env bash
set -euo pipefail

# RustDrive SMART Collector
# Runs as root, discovers SSD/HDD block devices (/dev/sd*, /dev/nvme*n*),
# runs `smartctl -j -a`, and safely writes aggregated JSON into
# /run/rustdrive/smart.json (0640 root:rustdrive) using O_EXCL tempfiles to
# prevent symlink attacks from unprivileged users.

RUN_DIR="${RUSTDRIVE_RUN_DIR:-/run/rustdrive}"
OUT_FILE="${RUSTDRIVE_SMART_FILE:-${RUN_DIR}/smart.json}"
SKIP_STANDBY="${SMART_SKIP_STANDBY:-0}"

if [[ ! -d "$RUN_DIR" ]]; then
  mkdir -p "$RUN_DIR"
fi
chmod 0750 "$RUN_DIR"
if [[ "${EUID}" -eq 0 ]] && getent group rustdrive >/dev/null 2>&1; then
  chown root:rustdrive "$RUN_DIR"
fi

discover_disks() {
  if command -v lsblk >/dev/null 2>&1; then
    lsblk -dnpo NAME,TYPE 2>/dev/null \
      | awk '$2 == "disk" && ($1 ~ /^\/dev\/sd[a-z]+$/ || $1 ~ /^\/dev\/nvme[0-9]+n[0-9]+$/) { print $1 }' \
      | sort -u
    return 0
  fi

  shopt -s nullglob
  local dev
  for dev in /dev/sd[a-z] /dev/sd[a-z][a-z] /dev/nvme[0-9]n[0-9]; do
    [[ -b "$dev" ]] && printf '%s\n' "$dev"
  done
  shopt -u nullglob
}

mapfile -t DISKS < <(discover_disks)

SMARTCTL_BIN="$(command -v smartctl || true)"

python3 - "$RUN_DIR" "$OUT_FILE" "$SMARTCTL_BIN" "$SKIP_STANDBY" "${DISKS[@]}" <<'PY'
import datetime
import grp
import json
import os
import shutil
import subprocess
import sys
import tempfile

run_dir = sys.argv[1]
out_path = sys.argv[2]
smartctl_bin = sys.argv[3]
skip_standby = sys.argv[4] == "1"
disks = [d for d in sys.argv[5:] if d]

previous_by_dev = {}
if skip_standby and os.path.exists(out_path) and not os.path.islink(out_path):
    try:
        with open(out_path, "r", encoding="utf-8") as fh:
            prev = json.load(fh)
        for item in prev.get("devices", []):
            dev = item.get("device")
            if dev:
                previous_by_dev[dev] = item
    except Exception:
        pass

devices = []
if smartctl_bin:
    for dev in disks:
        cmd = [smartctl_bin]
        if skip_standby:
            cmd.extend(["-n", "standby"])
        cmd.extend(["-j", "-a", dev])

        proc = subprocess.run(cmd, capture_output=True, text=True, check=False)
        # smartctl bit 1 (exit code 2) with -n standby means device is in standby
        if skip_standby and (proc.returncode & 2) and dev in previous_by_dev:
            entry = dict(previous_by_dev[dev])
            entry["standby"] = True
            devices.append(entry)
            continue

        raw = proc.stdout.strip()
        if not raw:
            continue
        try:
            parsed = json.loads(raw)
        except json.JSONDecodeError:
            continue

        devices.append({
            "device": dev,
            "standby": False,
            "smartctl": parsed,
        })

payload = {
    "collected_at": datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
    "devices": devices,
}

# NamedTemporaryFile uses O_CREAT | O_EXCL | O_RDWR internally, preventing symlink attacks
tmp_path = None
try:
    with tempfile.NamedTemporaryFile(
        mode="w",
        encoding="utf-8",
        dir=run_dir,
        prefix=".smart-",
        suffix=".tmp",
        delete=False,
    ) as tmp_fh:
        tmp_path = tmp_fh.name
        json.dump(payload, tmp_fh, ensure_ascii=False, indent=2)
        tmp_fh.write("\n")
        tmp_fh.flush()
        os.fsync(tmp_fh.fileno())

    os.chmod(tmp_path, 0o640)
    if os.geteuid() == 0:
        try:
            grp.getgrnam("rustdrive")
            shutil.chown(tmp_path, user="root", group="rustdrive")
        except KeyError:
            pass

    os.replace(tmp_path, out_path)
    tmp_path = None
finally:
    if tmp_path and os.path.exists(tmp_path):
        try:
            os.unlink(tmp_path)
        except OSError:
            pass
PY
