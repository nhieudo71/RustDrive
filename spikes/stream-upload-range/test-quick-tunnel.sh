#!/usr/bin/env bash
set -euo pipefail

# Spike T0.4 test script: upload 120 MiB in 32 MiB tus chunks over Cloudflare Quick Tunnel.
# Requires: cloudflared, curl, sha256sum, dd, cargo.

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$SCRIPT_DIR"

HOST="127.0.0.1"
PORT="${PORT:-8080}"
TMP_DIR="${TMP_DIR:-/tmp/rustdrive-tunnel-tmp}"
BLOBS_DIR="${BLOBS_DIR:-$SCRIPT_DIR/tunnel-blobs}"
TOTAL_BYTES=$(( 120 * 1024 * 1024 )) # 120 MiB
CHUNK_BYTES=$(( 32 * 1024 * 1024 ))  # 32 MiB (< 100 MB Cloudflare Quick Tunnel body cap)

if ! command -v cloudflared >/dev/null 2>&1; then
  echo "ERROR: cloudflared is not installed or not in PATH." >&2
  exit 1
fi

mkdir -p "$TMP_DIR" "$BLOBS_DIR"
SRC_FILE="$(mktemp "${TMP_DIR}/tunnel-src-XXXXXX.bin")"
DL_FILE="$(mktemp "${TMP_DIR}/tunnel-dl-XXXXXX.bin")"
SERVER_LOG="$(mktemp "${TMP_DIR}/tunnel-server-XXXXXX.log")"
CF_LOG="$(mktemp "${TMP_DIR}/cloudflared-XXXXXX.log")"
SERVER_PID=""
CF_PID=""

cleanup() {
  if [[ -n "$CF_PID" ]] && kill -0 "$CF_PID" 2>/dev/null; then
    kill -TERM "$CF_PID" 2>/dev/null || true
    wait "$CF_PID" 2>/dev/null || true
  fi
  if [[ -n "$SERVER_PID" ]] && kill -0 "$SERVER_PID" 2>/dev/null; then
    kill -INT "$SERVER_PID" 2>/dev/null || true
    wait "$SERVER_PID" 2>/dev/null || true
  fi
  rm -f "$SRC_FILE" "$DL_FILE" "$SERVER_LOG" "$CF_LOG"
}
trap cleanup EXIT

echo "[1/5] Building release binary..."
cargo build --release
BIN="$SCRIPT_DIR/target/release/rustdrive-spike-upload"

echo "[2/5] Creating 120 MiB test file..."
dd if=/dev/urandom of="$SRC_FILE" bs=1M count=120 status=none
SRC_SHA256="$(sha256sum "$SRC_FILE" | awk '{print $1}')"
echo "Source SHA-256: $SRC_SHA256"

echo "[3/5] Starting spike server and Cloudflare Quick Tunnel..."
HOST="$HOST" PORT="$PORT" TMP_DIR="$TMP_DIR" BLOBS_DIR="$BLOBS_DIR" \
  "$BIN" >"$SERVER_LOG" 2>&1 &
SERVER_PID=$!

for _ in $(seq 1 50); do
  if curl -fsS "http://${HOST}:${PORT}/health" >/dev/null 2>&1; then
    break
  fi
  sleep 0.1
done

cloudflared tunnel --no-autoupdate --url "http://${HOST}:${PORT}" >"$CF_LOG" 2>&1 &
CF_PID=$!

TUNNEL_URL=""
for _ in $(seq 1 60); do
  TUNNEL_URL="$(grep -oE 'https://[a-zA-Z0-9-]+\.trycloudflare\.com' "$CF_LOG" | head -n 1 || true)"
  if [[ -n "$TUNNEL_URL" ]]; then
    break
  fi
  sleep 0.5
done

if [[ -z "$TUNNEL_URL" ]]; then
  echo "ERROR: Timed out waiting for trycloudflare.com URL. Log:" >&2
  cat "$CF_LOG" >&2
  exit 1
fi
echo "Quick Tunnel URL: $TUNNEL_URL"

# Wait for DNS propagation of trycloudflare.com subdomain
for _ in $(seq 1 30); do
  if curl -fsS "${TUNNEL_URL}/health" >/dev/null 2>&1; then
    break
  fi
  sleep 1
done
curl -fsS "${TUNNEL_URL}/health" >/dev/null

echo "[4/5] Uploading 120 MiB in 32 MiB tus chunks via Quick Tunnel (with HEAD resume check)..."
CREATE_HEADERS="$(curl -fsS -D - -o /dev/null -X POST \
  -H "Upload-Length: $TOTAL_BYTES" \
  "${TUNNEL_URL}/uploads")"
LOCATION="$(printf '%s' "$CREATE_HEADERS" | tr -d '\r' | awk 'tolower($1)=="location:"{print $2}')"
BLOB_ID="${LOCATION#/uploads/}"

OFFSET=0
CHUNK_IDX=0
while (( OFFSET < TOTAL_BYTES )); do
  CHUNK_IDX=$(( CHUNK_IDX + 1 ))
  REMAINING=$(( TOTAL_BYTES - OFFSET ))
  LEN=$(( REMAINING < CHUNK_BYTES ? REMAINING : CHUNK_BYTES ))

  echo "  PATCH #${CHUNK_IDX}: offset=${OFFSET}, len=${LEN}"
  dd if="$SRC_FILE" bs=1M skip=$(( OFFSET / 1048576 )) count=$(( (LEN + 1048575) / 1048576 )) status=none \
    | head -c "$LEN" \
    | curl -fsS -D - -o /dev/null -X PATCH \
        -H "Upload-Offset: $OFFSET" \
        -H "Content-Type: application/offset+octet-stream" \
        --data-binary @- \
        "${TUNNEL_URL}${LOCATION}" >/dev/null

  # Simulate resume check via HEAD after chunk 2
  if (( CHUNK_IDX == 2 )); then
    HEAD_HEADERS="$(curl -fsS -I "${TUNNEL_URL}${LOCATION}")"
    SERVER_OFFSET="$(printf '%s' "$HEAD_HEADERS" | tr -d '\r' | awk 'tolower($1)=="upload-offset:"{print $2}')"
    echo "  HEAD resume check -> server Upload-Offset=${SERVER_OFFSET}"
    OFFSET="$SERVER_OFFSET"
  else
    OFFSET=$(( OFFSET + LEN ))
  fi
done

echo "[5/5] Verifying blob via Quick Tunnel download & SHA-256..."
curl -fsS -o "$DL_FILE" "${TUNNEL_URL}/blobs/${BLOB_ID}"
DL_SHA256="$(sha256sum "$DL_FILE" | awk '{print $1}')"
echo "Downloaded SHA-256: $DL_SHA256"

if [[ "$DL_SHA256" != "$SRC_SHA256" ]]; then
  echo "ERROR: SHA-256 mismatch over Quick Tunnel!" >&2
  exit 1
fi

rm -f "${BLOBS_DIR}/${BLOB_ID}"
echo "PASS: T0.4 120 MiB tus upload + resume + download over Quick Tunnel succeeded."
