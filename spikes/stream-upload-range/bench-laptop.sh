#!/usr/bin/env bash
set -euo pipefail

# Spike T0.3 benchmark script for target Ubuntu laptop (Intel Core i7-620M, SSD + HDD).
# Usage:
#   TMP_DIR=/var/tmp/rustdrive-tmp BLOBS_DIR=/mnt/hdd/rustdrive-blobs ./bench-laptop.sh

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$SCRIPT_DIR"

HOST="${HOST:-127.0.0.1}"
PORT="${PORT:-18080}"
TMP_DIR="${TMP_DIR:-/tmp/rustdrive-bench-tmp}"
BLOBS_DIR="${BLOBS_DIR:-$SCRIPT_DIR/bench-blobs}"
TOTAL_BYTES="${TOTAL_BYTES:-5368709120}" # 5 GiB
CHUNK_BYTES="${CHUNK_BYTES:-33554432}"   # 32 MiB

mkdir -p "$TMP_DIR" "$BLOBS_DIR"
TEST_SRC="$(mktemp "${TMP_DIR}/bench-src-XXXXXX.bin")"
DL_OUT="$(mktemp "${TMP_DIR}/bench-dl-XXXXXX.bin")"
SERVER_LOG="$(mktemp "${TMP_DIR}/bench-server-XXXXXX.log")"
SERVER_PID=""

cleanup() {
  if [[ -n "$SERVER_PID" ]] && kill -0 "$SERVER_PID" 2>/dev/null; then
    kill -INT "$SERVER_PID" 2>/dev/null || true
    wait "$SERVER_PID" 2>/dev/null || true
  fi
  rm -f "$TEST_SRC" "$DL_OUT" "$SERVER_LOG"
}
trap cleanup EXIT

echo "[1/6] Building release binary..."
cargo build --release
BIN="$SCRIPT_DIR/target/release/rustdrive-spike-upload"

echo "[2/6] Generating ${TOTAL_BYTES}-byte test payload at $TEST_SRC..."
CHUNK_COUNT=$(( (TOTAL_BYTES + CHUNK_BYTES - 1) / CHUNK_BYTES ))
dd if=/dev/urandom of="$TEST_SRC" bs=1M count=32 status=none
# Repeat the 32 MiB block up to TOTAL_BYTES for fast deterministic multi-GB generation
python3 - "$TEST_SRC" "$TOTAL_BYTES" <<'PY'
import sys
path, target = sys.argv[1], int(sys.argv[2])
with open(path, "rb") as f:
    seed = f.read()
with open(path, "wb") as f:
    written = 0
    while written < target:
        to_write = min(len(seed), target - written)
        f.write(seed[:to_write])
        written += to_write
PY

SRC_SHA256="$(sha256sum "$TEST_SRC" | awk '{print $1}')"
echo "Source SHA-256: $SRC_SHA256"

echo "[3/6] Starting server on http://${HOST}:${PORT}..."
HOST="$HOST" PORT="$PORT" TMP_DIR="$TMP_DIR" BLOBS_DIR="$BLOBS_DIR" \
  "$BIN" >"$SERVER_LOG" 2>&1 &
SERVER_PID=$!

for _ in $(seq 1 50); do
  if curl -fsS "http://${HOST}:${PORT}/health" >/dev/null 2>&1; then
    break
  fi
  sleep 0.1
done
curl -fsS "http://${HOST}:${PORT}/health" >/dev/null

echo "[4/6] Uploading $TOTAL_BYTES bytes in $CHUNK_COUNT x 32 MiB tus PATCH chunks..."
CREATE_HEADERS="$(curl -fsS -D - -o /dev/null -X POST \
  -H "Upload-Length: $TOTAL_BYTES" \
  "http://${HOST}:${PORT}/uploads")"
LOCATION="$(printf '%s' "$CREATE_HEADERS" | tr -d '\r' | awk 'tolower($1)=="location:"{print $2}')"
BLOB_ID="${LOCATION#/uploads/}"
echo "Upload ID: $BLOB_ID"

T0="$(date +%s.%N)"
OFFSET=0
while (( OFFSET < TOTAL_BYTES )); do
  REMAINING=$(( TOTAL_BYTES - OFFSET ))
  LEN=$(( REMAINING < CHUNK_BYTES ? REMAINING : CHUNK_BYTES ))

  PATCH_RESP="$(dd if="$TEST_SRC" bs=1M skip=$(( OFFSET / 1048576 )) count=$(( (LEN + 1048575) / 1048576 )) status=none \
    | head -c "$LEN" \
    | curl -fsS -D - -o /dev/null -X PATCH \
        -H "Upload-Offset: $OFFSET" \
        -H "Content-Type: application/offset+octet-stream" \
        --data-binary @- \
        "http://${HOST}:${PORT}${LOCATION}")"

  OFFSET=$(( OFFSET + LEN ))
  if [[ -r "/proc/${SERVER_PID}/status" ]]; then
    RSS_LINE="$(grep -E '^(VmRSS|VmHWM):' "/proc/${SERVER_PID}/status" | tr '\n' ' ')"
    printf "\r  uploaded %d / %d bytes | %s" "$OFFSET" "$TOTAL_BYTES" "$RSS_LINE"
  fi
done
echo ""
T1="$(date +%s.%N)"

UPLOAD_MBPS="$(python3 -c "print(f'{($TOTAL_BYTES / (1024*1024)) / ($T1 - $T0):.2f}')")"
echo "Upload completed in $(python3 -c "print(f'{$T1 - $T0:.2f}')")s (${UPLOAD_MBPS} MiB/s)"

BLOB_PATH="${BLOBS_DIR}/${BLOB_ID}"
BLOB_SHA256="$(sha256sum "$BLOB_PATH" | awk '{print $1}')"
echo "Blob SHA-256:   $BLOB_SHA256"
if [[ "$BLOB_SHA256" != "$SRC_SHA256" ]]; then
  echo "ERROR: SHA-256 mismatch!" >&2
  exit 1
fi

echo "[5/6] Testing HTTP Range & full streaming download..."
RANGE_STATUS="$(curl -sS -o "$DL_OUT" -w '%{http_code}' -H "Range: bytes=0-1048575" "http://${HOST}:${PORT}/blobs/${BLOB_ID}")"
if [[ "$RANGE_STATUS" != "206" ]] || [[ "$(wc -c < "$DL_OUT")" != "1048576" ]]; then
  echo "ERROR: Range check failed (status=$RANGE_STATUS)" >&2
  exit 1
fi

D0="$(date +%s.%N)"
curl -fsS -o /dev/null "http://${HOST}:${PORT}/blobs/${BLOB_ID}"
D1="$(date +%s.%N)"
DL_MBPS="$(python3 -c "print(f'{($TOTAL_BYTES / (1024*1024)) / ($D1 - $D0):.2f}')")"
echo "Full download throughput: ${DL_MBPS} MiB/s"

echo "[6/6] Peak server memory from /proc/${SERVER_PID}/status:"
grep -E '^(VmRSS|VmHWM):' "/proc/${SERVER_PID}/status" || true
rm -f "$BLOB_PATH"
echo "PASS: T0.3 5 GiB SSD->HDD streaming benchmark succeeded."
