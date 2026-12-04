#!/usr/bin/env bash
set -euo pipefail

# RustDrive Cloudflare Quick Tunnel Wrapper
# Launches cloudflared quick tunnel, parses stderr line-by-line for the
# ephemeral https://*.trycloudflare.com URL, and atomically writes it to
# /run/rustdrive/tunnel/quick-tunnel-url (0640, owned by rustdrive:rustdrive)
# using mktemp inside /run/rustdrive/tunnel.

UPSTREAM_URL="${RUSTDRIVE_UPSTREAM_URL:-http://127.0.0.1:8181}"
TUNNEL_DIR="${RUSTDRIVE_TUNNEL_DIR:-/run/rustdrive/tunnel}"
URL_FILE="${RUSTDRIVE_QUICK_TUNNEL_FILE:-${TUNNEL_DIR}/quick-tunnel-url}"
CLOUDFLARED_BIN="${CLOUDFLARED_BIN:-$(command -v cloudflared || true)}"

if [[ -z "$CLOUDFLARED_BIN" || ! -x "$CLOUDFLARED_BIN" ]]; then
  echo "ERROR: cloudflared binary not found in PATH." >&2
  exit 1
fi

mkdir -p "$TUNNEL_DIR"
chmod 0750 "$TUNNEL_DIR"
if [[ "${EUID}" -eq 0 ]] && id -u rustdrive >/dev/null 2>&1; then
  chown rustdrive:rustdrive "$TUNNEL_DIR"
fi

# Clear any stale URL from a previous tunnel instance
rm -f "$URL_FILE"

FIFO_DIR="$(mktemp -d "${TUNNEL_DIR}/.cf-fifo.XXXXXX")"
chmod 0700 "$FIFO_DIR"
FIFO_PATH="${FIFO_DIR}/stream.fifo"
mkfifo "$FIFO_PATH"

CF_PID=""
cleanup() {
  local rc=$?
  trap - EXIT INT TERM
  if [[ -n "$CF_PID" ]] && kill -0 "$CF_PID" 2>/dev/null; then
    kill -TERM "$CF_PID" 2>/dev/null || true
    wait "$CF_PID" 2>/dev/null || true
  fi
  rm -rf "$FIFO_DIR"
  rm -f "$URL_FILE"
  exit "$rc"
}
trap cleanup EXIT INT TERM

write_url_atomic() {
  local url="$1"
  local tmp_file
  tmp_file="$(mktemp "${TUNNEL_DIR}/.quick-tunnel-url.XXXXXX")"
  printf '%s\n' "$url" > "$tmp_file"
  chmod 0640 "$tmp_file"
  if [[ "${EUID}" -eq 0 ]] && id -u rustdrive >/dev/null 2>&1; then
    chown rustdrive:rustdrive "$tmp_file"
  fi
  mv -f "$tmp_file" "$URL_FILE"
}

echo "Starting Cloudflare Quick Tunnel for ${UPSTREAM_URL}..." >&2
"$CLOUDFLARED_BIN" tunnel --no-autoupdate --url "$UPSTREAM_URL" >"$FIFO_PATH" 2>&1 &
CF_PID=$!

LAST_URL=""
while IFS= read -r line; do
  printf '%s\n' "$line" >&2
  if [[ "$line" =~ (https://[a-z0-9-]+\.trycloudflare\.com) ]]; then
    DETECTED_URL="${BASH_REMATCH[1]}"
    if [[ "$DETECTED_URL" != "$LAST_URL" ]]; then
      write_url_atomic "$DETECTED_URL"
      LAST_URL="$DETECTED_URL"
      echo "Published Quick Tunnel URL to ${URL_FILE}: ${DETECTED_URL}" >&2
    fi
  fi
done < "$FIFO_PATH"

wait "$CF_PID"
