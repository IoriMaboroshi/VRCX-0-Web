#!/usr/bin/env bash
# End-to-end check of runtime token rotation:
#   1. the old token works before the rotation;
#   2. rotating without a valid current token is refused;
#   3. rotating with the current token succeeds, and from then on the new token
#      is the only one accepted;
#   4. clearing the token turns the host open;
#   5. the original token is restored at the end so the running setup keeps
#      working.
set -uo pipefail
cd "$(dirname "$0")/../.."

ORIGINAL="$(tr -d '\r\n' <crates/host-web/.web-token)"
NEW_TOKEN='rotated-token-abc123'
PASS=0
FAIL=0

check() {
    local label="$1" expected="$2" actual="$3"
    if [ "$expected" = "$actual" ]; then
        echo "  OK   $label: $actual"
        PASS=$((PASS + 1))
    else
        echo "  FAIL $label: expected $expected, got $actual"
        FAIL=$((FAIL + 1))
    fi
}

probe() {
    curl -s -o /dev/null -w '%{http_code}' \
        -X POST http://127.0.0.1:8790/api/command \
        -H 'content-type: application/json' \
        -H "authorization: Bearer $1" \
        -d '{"command":"app__get_host_capabilities","args":{}}'
}

rotate() {
    curl -s -o /dev/null -w '%{http_code}' \
        -X POST http://127.0.0.1:8790/api/command \
        -H 'content-type: application/json' \
        -H "authorization: Bearer $1" \
        -d "{\"command\":\"web__rotate_token\",\"args\":{\"token\":\"$2\"}}"
}

requires_token() {
    curl -s http://127.0.0.1:8790/api/health \
        | grep -o '"requiresToken":[a-z]*' | cut -d: -f2
}

echo "=== before rotation ==="
check "original token works" 200 "$(probe "$ORIGINAL")"
check "unrelated token refused" 401 "$(probe 'not-a-real-token')"
check "host requires a token" "true" "$(requires_token)"

echo "=== rotation is authenticated ==="
check "rotate with a wrong token is refused" 401 "$(rotate 'not-a-real-token' "$NEW_TOKEN")"
check "original token still works" 200 "$(probe "$ORIGINAL")"

echo "=== rotate with the current token ==="
check "rotate succeeds" 200 "$(rotate "$ORIGINAL" "$NEW_TOKEN")"
check "new token works" 200 "$(probe "$NEW_TOKEN")"
check "old token no longer works" 401 "$(probe "$ORIGINAL")"

echo "=== clearing the token opens the host ==="
check "clear succeeds" 200 "$(rotate "$NEW_TOKEN" '')"
check "host no longer requires a token" "false" "$(requires_token)"
check "any token is accepted" 200 "$(probe 'anything-at-all')"

echo "=== restore the original token ==="
check "restore succeeds" 200 "$(rotate '' "$ORIGINAL")"
check "original token works again" 200 "$(probe "$ORIGINAL")"
check "unrelated token refused again" 401 "$(probe 'not-a-real-token')"
check "host requires a token again" "true" "$(requires_token)"

echo
echo "passed=$PASS failed=$FAIL"
[ "$FAIL" = "0" ]
