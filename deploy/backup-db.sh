#!/usr/bin/env bash
set -euo pipefail

# RustDrive Backup & Restore Script
# 1. Uses `sqlite3 .backup` for WAL-safe online snapshot from SSD -> HDD (/mnt/data/backups).
# 2. Runs `PRAGMA integrity_check` on the backup snapshot before finalizing.
# 3. Applies retention policy (default 30 days, always keeping at least 7 backups).
# 4. Optionally mirrors /mnt/data/blobs + /mnt/data/backups to an external USB drive via rsync.
# 5. Supports --restore <backup-file> for tested disaster recovery.

DB_PATH="${DB_PATH:-/var/lib/rustdrive/rustdrive.db}"
BLOBS_DIR="${BLOBS_DIR:-/mnt/data/blobs}"
BACKUP_DIR="${BACKUP_DIR:-/mnt/data/backups}"
RETENTION_DAYS="${RETENTION_DAYS:-30}"
MIN_KEEP="${MIN_KEEP:-7}"
COMPRESS="${COMPRESS:-1}"
USB_DEST="${USB_BACKUP_DIR:-}"
CHECK_USB_MOUNT="${CHECK_USB_MOUNT:-1}"
RESTORE_FILE=""

usage() {
  cat <<'EOF'
Usage:
  sudo ./backup-db.sh [OPTIONS]
  sudo ./backup-db.sh --restore /mnt/data/backups/rustdrive-YYYYmmdd-HHMMSS.db[.gz]

Options:
  --db <path>            Source SQLite DB on SSD (default: /var/lib/rustdrive/rustdrive.db).
  --backup-dir <dir>     Destination backup directory on HDD (default: /mnt/data/backups).
  --blobs-dir <dir>      Blobs directory on HDD (default: /mnt/data/blobs).
  --retention-days <N>   Delete backups older than N days (default: 30).
  --min-keep <N>         Always keep at least N most recent backups (default: 7).
  --no-compress          Store uncompressed .db instead of .db.gz.
  --usb-dest <dir>       Optional mounted external USB path for rsync mirror.
  --no-usb-mount-check   Allow --usb-dest even if it is not a mountpoint (for testing).
  --restore <file>       Restore SQLite DB from a backup (.db or .db.gz).
  -h, --help             Show this help message.
EOF
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --db)
      DB_PATH="${2:?Missing value for --db}"
      shift 2
      ;;
    --backup-dir)
      BACKUP_DIR="${2:?Missing value for --backup-dir}"
      shift 2
      ;;
    --blobs-dir)
      BLOBS_DIR="${2:?Missing value for --blobs-dir}"
      shift 2
      ;;
    --retention-days)
      RETENTION_DAYS="${2:?Missing value for --retention-days}"
      shift 2
      ;;
    --min-keep)
      MIN_KEEP="${2:?Missing value for --min-keep}"
      shift 2
      ;;
    --no-compress)
      COMPRESS=0
      shift
      ;;
    --usb-dest)
      USB_DEST="${2:?Missing value for --usb-dest}"
      shift 2
      ;;
    --no-usb-mount-check)
      CHECK_USB_MOUNT=0
      shift
      ;;
    --restore)
      RESTORE_FILE="${2:?Missing value for --restore}"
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

if ! command -v sqlite3 >/dev/null 2>&1; then
  echo "ERROR: sqlite3 CLI is required (sudo apt-get install -y sqlite3)." >&2
  exit 1
fi

restore_database() {
  local src="$1"
  if [[ ! -f "$src" ]]; then
    echo "ERROR: Backup file not found: $src" >&2
    exit 1
  fi

  local ts tmp_restore
  ts="$(date +%Y%m%d-%H%M%S)"
  tmp_restore="$(mktemp "${DB_PATH}.restore.XXXXXX")"
  trap 'rm -f "$tmp_restore"' EXIT

  if [[ "$src" == *.gz ]]; then
    gzip -dc "$src" > "$tmp_restore"
  else
    cp -f "$src" "$tmp_restore"
  fi

  local check_res
  check_res="$(sqlite3 "$tmp_restore" "PRAGMA integrity_check;")"
  if [[ "$check_res" != "ok" ]]; then
    echo "ERROR: Backup integrity_check failed: $check_res" >&2
    exit 1
  fi

  if command -v systemctl >/dev/null 2>&1 && systemctl is-active --quiet rustdrive.service 2>/dev/null; then
    echo "Stopping rustdrive.service..."
    systemctl stop rustdrive.service
  fi

  mkdir -p "$(dirname "$DB_PATH")"
  if [[ -f "$DB_PATH" ]]; then
    cp -a "$DB_PATH" "${DB_PATH}.pre-restore.${ts}"
  fi
  rm -f "${DB_PATH}-wal" "${DB_PATH}-shm"

  mv -f "$tmp_restore" "$DB_PATH"
  chmod 0640 "$DB_PATH"
  if id -u rustdrive >/dev/null 2>&1; then
    chown rustdrive:rustdrive "$DB_PATH"
  fi
  trap - EXIT

  if command -v rustdrive >/dev/null 2>&1; then
    echo "Running rustdrive fsck to verify DB <-> HDD blobs consistency..."
    rustdrive fsck --config /etc/rustdrive/rustdrive.toml || echo "WARNING: rustdrive fsck exited non-zero; inspect logs." >&2
  fi

  if command -v systemctl >/dev/null 2>&1 && systemctl list-unit-files | grep -q '^rustdrive\.service'; then
    echo "Starting rustdrive.service..."
    systemctl start rustdrive.service
  fi

  echo "Database restored successfully from ${src}."
}

if [[ -n "$RESTORE_FILE" ]]; then
  restore_database "$RESTORE_FILE"
  exit 0
fi

if [[ ! -f "$DB_PATH" ]]; then
  echo "ERROR: Source SQLite database not found: $DB_PATH" >&2
  exit 1
fi

mkdir -p "$BACKUP_DIR"

TS="$(date +%Y%m%d-%H%M%S)"
RAW_TMP="${BACKUP_DIR}/.rustdrive-${TS}.db.tmp"
trap 'rm -f "$RAW_TMP" "${RAW_TMP}.gz"' EXIT

echo "[1/3] Running WAL-safe sqlite3 .backup from ${DB_PATH}..."
sqlite3 -readonly "$DB_PATH" ".timeout 10000" ".backup '${RAW_TMP}'"

INTEGRITY="$(sqlite3 "$RAW_TMP" "PRAGMA integrity_check;")"
if [[ "$INTEGRITY" != "ok" ]]; then
  echo "ERROR: Backup integrity_check failed: ${INTEGRITY}" >&2
  exit 1
fi

if [[ "$COMPRESS" -eq 1 ]]; then
  FINAL_FILE="${BACKUP_DIR}/rustdrive-${TS}.db.gz"
  gzip -9 -c "$RAW_TMP" > "${RAW_TMP}.gz"
  rm -f "$RAW_TMP"
  chmod 0640 "${RAW_TMP}.gz"
  mv -f "${RAW_TMP}.gz" "$FINAL_FILE"
else
  FINAL_FILE="${BACKUP_DIR}/rustdrive-${TS}.db"
  chmod 0640 "$RAW_TMP"
  mv -f "$RAW_TMP" "$FINAL_FILE"
fi
trap - EXIT

echo "Created verified backup: ${FINAL_FILE} ($(du -h "$FINAL_FILE" | awk '{print $1}'))"

echo "[2/3] Applying retention policy (older than ${RETENTION_DAYS} days, keep at least ${MIN_KEEP})..."
mapfile -t ALL_BACKUPS < <(find "$BACKUP_DIR" -maxdepth 1 -type f \( -name 'rustdrive-*.db' -o -name 'rustdrive-*.db.gz' \) | sort -r)
if [[ "${#ALL_BACKUPS[@]}" -gt "$MIN_KEEP" ]]; then
  cutoff_epoch=$(( $(date +%s) - RETENTION_DAYS * 86400 ))
  idx=0
  for f in "${ALL_BACKUPS[@]}"; do
    idx=$((idx + 1))
    if [[ "$idx" -le "$MIN_KEEP" ]]; then
      continue
    fi
    mtime="$(stat -c %Y "$f" 2>/dev/null || echo 0)"
    if [[ "$mtime" -lt "$cutoff_epoch" ]]; then
      rm -f "$f"
      echo "Pruned expired backup: $f"
    fi
  done
fi

if [[ -n "$USB_DEST" ]]; then
  echo "[3/3] Syncing blobs and DB backups to external USB (${USB_DEST})..."
  if [[ "$CHECK_USB_MOUNT" -eq 1 ]] && ! mountpoint -q "$USB_DEST"; then
    echo "WARNING: ${USB_DEST} is not a mounted filesystem; skipping USB rsync to avoid filling root SSD." >&2
    exit 0
  fi
  if ! command -v rsync >/dev/null 2>&1; then
    echo "ERROR: rsync is required for --usb-dest." >&2
    exit 1
  fi
  mkdir -p "${USB_DEST}/blobs" "${USB_DEST}/backups"
  if [[ -d "$BLOBS_DIR" ]]; then
    rsync -aH --delete --info=stats1 "${BLOBS_DIR}/" "${USB_DEST}/blobs/"
  fi
  rsync -a --delete --info=stats1 "${BACKUP_DIR}/" "${USB_DEST}/backups/"
  sync
  echo "External USB mirror complete."
else
  echo "[3/3] No --usb-dest specified; skipping external USB rsync."
fi
