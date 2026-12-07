#!/usr/bin/env bash
# Verifies both auth modes of the web host:
#   1. token mode  — a wrong/absent token is rejected (unchanged behaviour)
#   2. open mode   — VRCX0_WEB_NO_TOKEN=1 accepts every request
# The host holds a single-instance lock, so the running instance is stopped
# first and restarted with the token at the end.
set -uo pipefail
export PATH="$HOME/.cargo/bin:$PATH"
cd "$(dirname "$0")/../.."

PORT_OPEN=8794
LOG_OPEN=/tmp/vrcx-0-web-open.log
PASS=0
FAIL=0

check() {
    local label="$1"
    local expected="$2"
    local actual="$3"
    if [ "$actual" = "$expected" ]; then
        echo "  OK   $label: $actual"
        PASS=$((PASS + 1))
    else
        echo "  FAIL $label: expected $expected, got $actual"
        FAIL=$((FAIL + 1))
    fi
}

stop_host() {
    local pid
    pid="$(pgrep -f 'target/debug/vrcx-0-web' | head -1)"
    if [ -n "$pid" ]; then
        kill "$pid" 2>/dev/null
        for _ in $(seq 1 20); do
            pgrep -f 'target/debug/vrcx-0-web' >/dev/null || break
            sleep 0.5
        done
    fi
}

echo "=== stop the token-mode host ==="
stop_host
sleep 1

echo "=== start an open host on $PORT_OPEN ==="
VRCX0_WEB_PORT="$PORT_OPEN" \
VRCX0_WEB_NO_TOKEN=1 \
VRCX0_WEB_SECRETS_KEY=open-mode-check \
VRCX0_WEB_STATIC_DIR="$PWD/dist-web" \
    setsid nohup ./target/debug/vrcx-0-web >"$LOG_OPEN" 2>&1 </dev/null &
sleep 8

if ! pgrep -f "target/debug/vrcx-0-web" >/dev/null; then
    echo "  FAIL open host did not start; log tail:"
    tail -20 "$LOG_OPEN"
    exit 1
fi

echo "=== open mode: no credentials at all ==="
check "health" 200 \
    "$(curl -s -o /dev/null -w '%{http_code}' "http://127.0.0.1:$PORT_OPEN/api/health")"
check "health requiresToken" "false" \
    "$(curl -s "http://127.0.0.1:$PORT_OPEN/api/health" | grep -o '"requiresToken":[a-z]*' | cut -d: -f2)"
check "command (no auth header)" 200 \
    "$(curl -s -o /dev/null -w '%{http_code}' -X POST "http://127.0.0.1:$PORT_OPEN/api/command" \
        -H 'content-type: application/json' \
        -d '{"command":"app__get_host_capabilities","args":{}}')"
check "command (wrong bearer)" 200 \
    "$(curl -s -o /dev/null -w '%{http_code}' -X POST "http://127.0.0.1:$PORT_OPEN/api/command" \
        -H 'content-type: application/json' -H 'authorization: Bearer nonsense' \
        -d '{"command":"app__get_host_capabilities","args":{}}')"
check "index.html (no auth)" 200 \
    "$(curl -s -o /dev/null -w '%{http_code}' "http://127.0.0.1:$PORT_OPEN/")"
check "media out of bounds" 404 \
    "$(curl -s -o /dev/null -w '%{http_code}' "http://127.0.0.1:$PORT_OPEN/media/asset/%2Fetc%2Fpasswd")"

echo "=== open host startup warning ==="
if grep -q 'WITHOUT a token' "$LOG_OPEN"; then
    echo "  OK   startup warns about the open host"
    PASS=$((PASS + 1))
else
    echo "  FAIL no open-host warning in the log"
    FAIL=$((FAIL + 1))
fi

echo "=== stop the open host, restart in token mode ==="
stop_host
sleep 1
setsid nohup bash crates/host-web/run.sh >/tmp/vrcx-0-web-run.log 2>&1 </dev/null &
sleep 8

TOKEN="$(tr -d '\r\n' <crates/host-web/.web-token)"
check "token mode: no credentials" 401 \
    "$(curl -s -o /dev/null -w '%{http_code}' -X POST 'http://127.0.0.1:8790/api/command' \
        -H 'content-type: application/json' \
        -d '{"command":"app__get_host_capabilities","args":{}}')"
check "token mode: wrong token" 401 \
    "$(curl -s -o /dev/null -w '%{http_code}' -X POST 'http://127.0.0.1:8790/api/command' \
        -H 'content-type: application/json' -H 'authorization: Bearer nonsense' \
        -d '{"command":"app__get_host_capabilities","args":{}}')"
check "token mode: right token" 200 \
    "$(curl -s -o /dev/null -w '%{http_code}' -X POST 'http://127.0.0.1:8790/api/command' \
        -H 'content-type: application/json' -H "authorization: Bearer $TOKEN" \
        -d '{"command":"app__get_host_capabilities","args":{}}')"
check "token mode: health requiresToken" "true" \
    "$(curl -s 'http://127.0.0.1:8790/api/health' | grep -o '"requiresToken":[a-z]*' | cut -d: -f2)"

echo
echo "passed=$PASS failed=$FAIL"
[ "$FAIL" = "0" ]
