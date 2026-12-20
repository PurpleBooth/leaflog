#!/usr/bin/env bash
# Starts the e2e stack: mock Supervisor + backend serving the built
# frontend. One script for every context: a plain checkout (cargo
# target dir, frontend dist under crates/) and the dagger/playwright
# module image (/stack, /srv/dist), where Playwright's webServer runs
# it with E2E_HOLD=1 and tears it down with SIGTERM — the EXIT trap
# below kills both servers. A caller that only wants a boot check
# leaves E2E_HOLD unset and gets a clean exit once healthy.
set -euo pipefail

cd "$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

PORT="${LEAFLOG_E2E_PORT:-8199}"
MOCK_PORT="${LEAFLOG_E2E_MOCK_PORT:-8198}"
PREFIX='/api/hassio_ingress/e2e'

if [ -x /stack/leaflog-backend ]; then
  BIN=/stack STATIC_DIR=/srv/dist
else
  BIN=./target/debug STATIC_DIR=crates/leaflog-frontend/dist
fi

WORK="$(mktemp -d)"
MOCK_HA_PORT="$MOCK_PORT" MOCK_HA_LANGUAGE='' "$BIN/mock-ha" &
mock_pid=$!
LEAFLOG_PORT="$PORT" LEAFLOG_ENV=dev LEAFLOG_DEV_PREFIX="$PREFIX" \
  LEAFLOG_STATIC_DIR="$STATIC_DIR" LEAFLOG_DB_PATH="$WORK/leaflog.db" \
  LEAFLOG_PHOTOS_DIR="$WORK/photos" \
  LEAFLOG_SUPERVISOR_URL="http://127.0.0.1:$MOCK_PORT" \
  "$BIN/leaflog-backend" &
backend_pid=$!
trap 'kill $mock_pid $backend_pid 2>/dev/null || true' EXIT

# bash-only health wait (no node/curl assumed). /dev/tcp takes a
# slash between host and port.
deadline=$(( $(date +%s) + 60 ))
until (echo > "/dev/tcp/127.0.0.1/$PORT") 2>/dev/null; do
  kill -0 "$mock_pid" "$backend_pid" 2>/dev/null || {
    echo "e2e servers died before becoming healthy" >&2; exit 1; }
  [ "$(date +%s)" -lt "$deadline" ] || {
    echo "e2e stack did not become healthy" >&2; exit 1; }
  sleep 0.5
done

if [ "${E2E_HOLD:-}" = "1" ]; then
  wait "$mock_pid" "$backend_pid"
fi
