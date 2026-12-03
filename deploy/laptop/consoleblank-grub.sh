#!/usr/bin/env bash
set -euo pipefail

# RustDrive GRUB consoleblank=60 setup (turns off laptop display after 60s idle)

GRUB_FILE="${GRUB_FILE:-/etc/default/grub}"
BLANK_SEC="${BLANK_SEC:-60}"

if [[ "${EUID}" -ne 0 ]]; then
  echo "ERROR: This script must be run as root (use sudo)." >&2
  exit 1
fi

if [[ ! -f "$GRUB_FILE" ]]; then
  echo "WARNING: $GRUB_FILE not found (container or non-GRUB bootloader); skipping GRUB update." >&2
  exit 0
fi

cp -a "$GRUB_FILE" "${GRUB_FILE}.bak.$(date +%Y%m%d%H%M%S)"

python3 - "$GRUB_FILE" "$BLANK_SEC" <<'PY'
import pathlib, re, sys

grub_path = pathlib.Path(sys.argv[1])
blank_sec = sys.argv[2]
text = grub_path.read_text(encoding="utf-8")

line_re = re.compile(r'^(GRUB_CMDLINE_LINUX_DEFAULT=)(["\'])(.*?)\2\s*$', re.MULTILINE)
m = line_re.search(text)
if m:
    quote = m.group(2)
    params = m.group(3).strip()
    if re.search(r'\bconsoleblank=\d+\b', params):
        new_params = re.sub(r'\bconsoleblank=\d+\b', f'consoleblank={blank_sec}', params)
    elif params:
        new_params = f'{params} consoleblank={blank_sec}'
    else:
        new_params = f'consoleblank={blank_sec}'
    replacement = f'{m.group(1)}{quote}{new_params}{quote}'
    updated = text[:m.start()] + replacement + text[m.end():]
else:
    suffix = "" if text.endswith("\n") else "\n"
    updated = f'{text}{suffix}GRUB_CMDLINE_LINUX_DEFAULT="consoleblank={blank_sec}"\n'

grub_path.write_text(updated, encoding="utf-8")
PY

if command -v update-grub >/dev/null 2>&1; then
  update-grub
elif command -v grub-mkconfig >/dev/null 2>&1 && [[ -d /boot/grub ]]; then
  grub-mkconfig -o /boot/grub/grub.cfg
else
  echo "WARNING: update-grub not found; GRUB config file updated but bootloader config was not regenerated." >&2
fi

# Apply immediately to active Linux virtual console if possible
if [[ -w /dev/tty1 ]] && command -v setterm >/dev/null 2>&1; then
  setterm --blank 1 --powerdown 1 >/dev/null 2>&1 < /dev/tty1 || true
fi

echo "Configured consoleblank=${BLANK_SEC} in ${GRUB_FILE}."
