#!/bin/sh
# SPDX-License-Identifier: LicenseRef-PolyForm-Noncommercial-1.0.0
# A demo of Field Notes with a fictional journal, in its own window. Starts
# dev_portal (its journal lives in a temp dir, never your data folder), seeds it
# with seed-demo.mjs, serves the built frontend on 127.0.0.1:5173 and opens it
# as a standalone Chrome window with a throwaway profile. Ctrl-C stops it all.
# usage: scripts/screenshots/demo.sh [hours]   (default 8; run `npm run build` first)
# DEMO_NO_WINDOW=1 skips opening the window.
set -eu
cd "$(dirname "$0")/../.."
ROOT=$(pwd)
HOURS=${1:-8}
LISTEN=5173
export PATH="/opt/homebrew/opt/rustup/bin:$HOME/.cargo/bin:$PATH"
[ -f build/index.html ] || { echo "No build/ yet: run npm run build first." >&2; exit 1; }

if lsof -nP -iTCP:"$LISTEN" -sTCP:LISTEN >/dev/null 2>&1; then
  echo "Port $LISTEN is already in use, most likely by another demo that's still running." >&2
  echo "Stop that one first (Ctrl-C in its terminal), or see what holds it: lsof -nP -iTCP:$LISTEN -sTCP:LISTEN" >&2
  exit 1
fi
TMP=$(mktemp -d -t fieldnotes-demo)
LOG="$TMP/portal.log"
# Stop a process and everything it started (cargo runs the test binary as a child).
killtree() { for c in $(pgrep -P "$1" 2>/dev/null); do killtree "$c"; done; kill "$1" 2>/dev/null || true; }
cleanup() {
  [ -n "${PORTAL:-}" ] && killtree "$PORTAL"
  [ -n "${SERVE:-}" ] && killtree "$SERVE"
  pkill -f "user-data-dir=$TMP/chrome" 2>/dev/null || true
}
trap cleanup EXIT INT TERM

echo "Starting dev_portal for ${HOURS}h (temp journal)…"
(cd src-tauri && FN_DEV_PORTAL_SECS=$((HOURS * 3600)) exec cargo test --lib portal::tests::dev_portal -- --ignored --nocapture) >"$LOG" 2>&1 &
PORTAL=$!
SERVE=""
until grep -q "DEV_PORTAL port=" "$LOG"; do
  kill -0 "$PORTAL" 2>/dev/null || { cat "$LOG" >&2; exit 1; }
  sleep 1
done
LINE=$(grep -o "DEV_PORTAL port=[0-9]* token=[^ ]*" "$LOG")
PORT=$(echo "$LINE" | sed 's/.*port=\([0-9]*\).*/\1/')
TOKEN=$(echo "$LINE" | sed 's/.*token=//')

echo "Seeding the demo journal…"
node scripts/screenshots/seed-demo.mjs "$PORT" "$TOKEN"

DEMO_TOKEN="$TOKEN" node scripts/screenshots/serve.mjs build "$PORT" "$LISTEN" &
SERVE=$!
sleep 1
kill -0 "$SERVE" 2>/dev/null || { echo "The web server didn't start (see above)." >&2; exit 1; }

URL="http://127.0.0.1:$LISTEN/"
echo
echo "Desktop:  $URL"
echo "Phone:    http://127.0.0.1:$LISTEN/m#t=$TOKEN"
echo "Stops at: $(date -v+"${HOURS}"H '+%a %H:%M'), or when you press Ctrl-C here."
echo
if [ -n "${DEMO_NO_WINDOW:-}" ]; then
  :
elif [ -d "/Applications/Google Chrome.app" ]; then
  open -na "Google Chrome" --args --app="$URL" --user-data-dir="$TMP/chrome" --no-first-run --no-default-browser-check --window-size=1280,820
else
  open "$URL"
fi
wait "$PORTAL"
