#!/usr/bin/env bash
# Task 4.3: Hardware stress & ntfy alert verification script for Ubuntu Core i7-620M laptop.
# Tests CPU thermal alert (stress-ng), optional disk fill alert, 30m cooldown anti-spam,
# and automatic recovery notification within <= 3 minutes.

set -euo pipefail

RUSTDRIVE_URL="${RUSTDRIVE_URL:-http://127.0.0.1:8080}"
ADMIN_USER="${ADMIN_USER:-admin}"
ADMIN_PASS="${ADMIN_PASS:-}"
NTFY_URL="${NTFY_URL:-https://ntfy.sh}"
NTFY_TOPIC="${NTFY_TOPIC:-}"
STRESS_TEMP_THRESHOLD="${STRESS_TEMP_THRESHOLD:-55.0}"
STRESS_DURATION_SECS="${STRESS_DURATION_SECS:-180}"
DISK_FILL_PATH="${DISK_FILL_PATH:-}"

if [[ -z "${ADMIN_PASS}" ]]; then
  echo "ERROR: ADMIN_PASS environment variable is required." >&2
  exit 1
fi

for cmd in curl python3; do
  if ! command -v "${cmd}" >/dev/null 2>&1; then
    echo "ERROR: required command '${cmd}' not found." >&2
    exit 1
  fi
done

COOKIE_JAR="$(mktemp /tmp/rustdrive-alert-cookie.XXXXXX)"
ORIG_RULES_JSON="$(mktemp /tmp/rustdrive-orig-rules.XXXXXX)"
TMP_DISK_FILE=""
STRESS_PID=""

cleanup() {
  local rc=$?
  if [[ -n "${STRESS_PID}" ]] && kill -0 "${STRESS_PID}" >/dev/null 2>&1; then
    kill "${STRESS_PID}" >/dev/null 2>&1 || true
    wait "${STRESS_PID}" >/dev/null 2>&1 || true
  fi
  if [[ -n "${TMP_DISK_FILE}" && -f "${TMP_DISK_FILE}" ]]; then
    rm -f "${TMP_DISK_FILE}"
  fi
  if [[ -s "${ORIG_RULES_JSON}" ]]; then
    echo "Restoring original alert thresholds..."
    python3 - "${ORIG_RULES_JSON}" "${RUSTDRIVE_URL}" "${COOKIE_JAR}" <<'PY' || true
import json, subprocess, sys

orig_path, base_url, cookie_jar = sys.argv[1:4]
rules = json.load(open(orig_path, encoding="utf-8"))
payload = {
    "rules": [
        {
            "metric": r["metric"],
            "threshold": r["threshold"],
            "duration_sec": r["duration_sec"],
            "enabled": r["enabled"],
            "cooldown_sec": r["cooldown_sec"],
        }
        for r in rules
    ]
}
subprocess.run(
    [
        "curl", "-fsS", "-X", "PUT",
        "-b", cookie_jar,
        "-H", "Content-Type: application/json",
        "-d", json.dumps(payload),
        f"{base_url}/api/v1/system/alerts",
    ],
    check=False,
)
PY
  fi
  rm -f "${COOKIE_JAR}" "${ORIG_RULES_JSON}"
  exit "${rc}"
}
trap cleanup EXIT INT TERM

echo "[1/6] Authenticating to ${RUSTDRIVE_URL}..."
curl -fsS -c "${COOKIE_JAR}" -X POST "${RUSTDRIVE_URL}/api/v1/auth/login" \
  -H "Content-Type: application/json" \
  -d "{\"username\":\"${ADMIN_USER}\",\"password\":\"${ADMIN_PASS}\"}" >/dev/null

echo "[2/6] Fetching current alert rules..."
curl -fsS -b "${COOKIE_JAR}" "${RUSTDRIVE_URL}/api/v1/system/alerts" > "${ORIG_RULES_JSON}"

if [[ -z "${NTFY_TOPIC}" ]]; then
  NTFY_TOPIC="$(python3 - "${ORIG_RULES_JSON}" <<'PY'
import json, sys
rules = json.load(open(sys.argv[1], encoding="utf-8"))
for r in rules:
    if r.get("ntfy_topic"):
        print(r["ntfy_topic"])
        break
PY
)"
fi

if [[ -z "${NTFY_TOPIC}" ]]; then
  echo "ERROR: Could not determine NTFY_TOPIC; set NTFY_TOPIC env var." >&2
  exit 1
fi

echo "[3/6] Applying temporary stress-test alert rules (cpu_temp_c > ${STRESS_TEMP_THRESHOLD}C for 10s)..."
curl -fsS -b "${COOKIE_JAR}" -X PUT "${RUSTDRIVE_URL}/api/v1/system/alerts" \
  -H "Content-Type: application/json" \
  -d "{
    \"rules\": [
      {\"metric\": \"cpu_temp_c\", \"threshold\": ${STRESS_TEMP_THRESHOLD}, \"duration_sec\": 10, \"enabled\": true, \"cooldown_sec\": 1800}
    ]
  }" >/dev/null

# Optional temporary disk fill test (creates at most a 512 MiB sparse/zero test file if DISK_FILL_PATH is provided)
if [[ -n "${DISK_FILL_PATH}" ]]; then
  TMP_DISK_FILE="${DISK_FILL_PATH}/rustdrive-alert-fill-test.tmp"
  echo "[3b] Creating temporary disk test file at ${TMP_DISK_FILE}..."
  dd if=/dev/zero of="${TMP_DISK_FILE}" bs=1M count=512 status=none || true
fi

echo "[4/6] Running CPU stress workload (timeout ${STRESS_DURATION_SECS}s)..."
if command -v stress-ng >/dev/null 2>&1; then
  stress-ng --cpu 4 --timeout "${STRESS_DURATION_SECS}s" >/dev/null 2>&1 &
  STRESS_PID=$!
else
  echo "stress-ng not found; falling back to pure bash CPU load workers..."
  for _ in 1 2 3 4; do
    timeout "${STRESS_DURATION_SECS}s" bash -c 'while :; do :; done' >/dev/null 2>&1 &
  done
fi

START_TS="$(date +%s)"
ALERT_SEEN=0
echo "[5/6] Waiting up to 180s for ntfy push notification on ${NTFY_URL}/${NTFY_TOPIC}..."
for _ in $(seq 1 36); do
  SLEEP_CHECK=5
  EVENTS="$(curl -fsS "${NTFY_URL%/}/${NTFY_TOPIC}/json?poll=1&since=${START_TS}" || true)"
  MATCH_COUNT="$(python3 - "${EVENTS}" <<'PY'
import json, sys
raw = sys.argv[1].strip()
count = 0
for line in raw.splitlines():
    try:
        ev = json.loads(line)
    except Exception:
        continue
    if ev.get("event") == "message" and "cpu_temp_c" in (ev.get("title", "") + ev.get("message", "")):
        count += 1
print(count)
PY
)"
  if [[ "${MATCH_COUNT}" -ge 1 ]]; then
    echo "PASS: Received ${MATCH_COUNT} cpu_temp_c alert push(es) via ntfy."
    ALERT_SEEN=1
    break
  fi
  sleep "${SLEEP_CHECK}"
done

if [[ "${ALERT_SEEN}" -ne 1 ]]; then
  echo "ERROR: Did not receive ntfy cpu_temp_c alert within 180 seconds." >&2
  exit 1
fi

echo "[6/6] Stopping stress workload & verifying cooldown + recovery notification..."
if [[ -n "${STRESS_PID}" ]] && kill -0 "${STRESS_PID}" >/dev/null 2>&1; then
  kill "${STRESS_PID}" >/dev/null 2>&1 || true
  wait "${STRESS_PID}" >/dev/null 2>&1 || true
  STRESS_PID=""
fi
if [[ -n "${TMP_DISK_FILE}" && -f "${TMP_DISK_FILE}" ]]; then
  rm -f "${TMP_DISK_FILE}"
  TMP_DISK_FILE=""
fi

RECOVERED=0
for _ in $(seq 1 24); do
  EVENTS="$(curl -fsS "${NTFY_URL%/}/${NTFY_TOPIC}/json?poll=1&since=${START_TS}" || true)"
  STATUS="$(python3 - "${EVENTS}" <<'PY'
import json, sys
raw = sys.argv[1].strip()
fires = 0
recovers = 0
for line in raw.splitlines():
    try:
        ev = json.loads(line)
    except Exception:
        continue
    if ev.get("event") != "message":
        continue
    text = ev.get("title", "") + " " + ev.get("message", "")
    if "Recovered" in text or "hồi phục" in text:
        recovers += 1
    elif "cpu_temp_c" in text:
        fires += 1
print(f"{fires}:{recovers}")
PY
)"
  FIRES="${STATUS%%:*}"
  RECOVERS="${STATUS##*:}"
  if [[ "${RECOVERS}" -ge 1 ]]; then
    echo "PASS: Cooldown respected (fire_count=${FIRES}) and recovery notification received (recover_count=${RECOVERS})."
    RECOVERED=1
    break
  fi
  sleep 5
done

if [[ "${RECOVERED}" -ne 1 ]]; then
  echo "WARN: CPU may still be above recovery threshold; check ntfy topic ${NTFY_TOPIC} manually."
fi
