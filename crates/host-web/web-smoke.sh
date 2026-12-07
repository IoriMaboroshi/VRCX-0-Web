#!/usr/bin/env bash
# End-to-end check of the web host serving a built frontend. Run inside WSL:
#   bash crates/host-web/web-smoke.sh
set -u
export PATH="$HOME/.cargo/bin:$PATH"
cd "$(dirname "$0")/../.."

export VRCX0_WEB_TOKEN="$(head -c 24 /dev/urandom | base64 | tr -d '=+/')"
export VRCX0_WEB_PORT=8793
export VRCX0_WEB_SECRETS_KEY=smoke
export VRCX0_WEB_STATIC_DIR="$PWD/dist-web"

nohup ./target/debug/vrcx-0-web > /tmp/vrcx-0-web-e2e.log 2>&1 &
PID=$!

code() { curl -s -o /dev/null -w "%{http_code}" "$@"; }

for i in $(seq 1 40); do
  curl -sf http://127.0.0.1:8793/api/health > /dev/null 2>&1 && break
  sleep 1
done

echo "=== static assets need no token (expect 200) ==="
echo "index:      $(code http://127.0.0.1:8793/)"
ASSET=$(grep -o '/assets/index-[A-Za-z0-9_-]*\.js' dist-web/index.html | head -1)
echo "asset $ASSET: $(code "http://127.0.0.1:8793$ASSET")"

echo "=== SPA deep link falls back to index (expect 200) ==="
echo "/friends:   $(code http://127.0.0.1:8793/friends)"

echo "=== path traversal (expect 404) ==="
echo "encoded:    $(code --path-as-is "http://127.0.0.1:8793/../../etc/passwd")"

echo "=== account routes still require a token (expect 401) ==="
echo "command:    $(code -X POST http://127.0.0.1:8793/api/command -H 'content-type: application/json' -d '{"command":"storage__get_all"}')"
echo "events:     $(code http://127.0.0.1:8793/api/events)"
echo "media:      $(code "http://127.0.0.1:8793/media/asset/%2Fetc%2Fpasswd")"

echo "=== health needs no token (expect 200) ==="
echo "health:     $(code http://127.0.0.1:8793/api/health)"

echo "=== cookie auth works for read-only GETs (expect 404, path not allowed) ==="
echo "media:      $(code -H "cookie: vrcx0_web_token=$VRCX0_WEB_TOKEN" "http://127.0.0.1:8793/media/asset/%2Fetc%2Fpasswd")"

echo "=== wrong cookie (expect 401) ==="
echo "media:      $(code -H 'cookie: vrcx0_web_token=wrongwrongwrongwrong' "http://127.0.0.1:8793/media/asset/%2Fetc%2Fpasswd")"

echo "=== bearer auth still works (expect 200) ==="
echo "command:    $(code -X POST http://127.0.0.1:8793/api/command -H "authorization: Bearer $VRCX0_WEB_TOKEN" -H 'content-type: application/json' -d '{"command":"storage__get_all"}')"

kill "$PID" 2>/dev/null
sleep 1
echo "=== log tail ==="
tail -20 /tmp/vrcx-0-web-e2e.log
