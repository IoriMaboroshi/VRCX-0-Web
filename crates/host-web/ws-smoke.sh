#!/usr/bin/env bash
# WebSocket check for crates/host-web. Run inside WSL: bash ws-smoke.sh
set -u
export PATH="$HOME/.cargo/bin:$PATH"
cd "$(dirname "$0")/../.."

export VRCX0_WEB_TOKEN="$(head -c 24 /dev/urandom | base64)"
export VRCX0_WEB_PORT=8792
export VRCX0_WEB_SECRETS_KEY=smoke

nohup ./target/debug/vrcx-0-web > /tmp/vrcx-0-web-ws.log 2>&1 &
PID=$!
for i in $(seq 1 40); do
  curl -sf http://127.0.0.1:8792/api/health > /dev/null 2>&1 && break
  sleep 1
done

python3 crates/host-web/ws-check.py

kill "$PID" 2>/dev/null
sleep 1
echo "=== log tail ==="
tail -4 /tmp/vrcx-0-web-ws.log
