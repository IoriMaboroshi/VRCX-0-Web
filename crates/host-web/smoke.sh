#!/usr/bin/env bash
# Smoke test for crates/host-web. Run inside WSL:
#   bash /tmp/smoke.sh
set -u
export PATH="$HOME/.cargo/bin:$PATH"
cd "$(dirname "$0")/../.."

export VRCX0_WEB_TOKEN="$(head -c 24 /dev/urandom | base64)"
export VRCX0_WEB_PORT=8791
export VRCX0_WEB_SECRETS_KEY=smoke

nohup ./target/debug/vrcx-0-web > /tmp/vrcx-0-web.log 2>&1 &
PID=$!
echo "pid=$PID"

AUTH="authorization: Bearer $VRCX0_WEB_TOKEN"
JSON="content-type: application/json"

for i in $(seq 1 40); do
  if curl -sf http://127.0.0.1:8791/api/health > /tmp/health.json 2>/dev/null; then
    echo "up after ${i}s"
    break
  fi
  sleep 1
done

echo "=== health ==="
cat /tmp/health.json
echo

echo "=== no auth (expect 401) ==="
curl -s -o /dev/null -w "%{http_code}\n" -X POST http://127.0.0.1:8791/api/command \
  -H "$JSON" -d '{"command":"storage__get_all"}'

echo "=== bad token (expect 401) ==="
curl -s -o /dev/null -w "%{http_code}\n" -X POST http://127.0.0.1:8791/api/command \
  -H "authorization: Bearer wrong" -H "$JSON" -d '{"command":"storage__get_all"}'

echo "=== storage__get_all ==="
curl -s -X POST http://127.0.0.1:8791/api/command -H "$AUTH" -H "$JSON" \
  -d '{"command":"storage__get_all","args":{}}' | head -c 600
echo

echo "=== app__get_host_capabilities ==="
curl -s -X POST http://127.0.0.1:8791/api/command -H "$AUTH" -H "$JSON" \
  -d '{"command":"app__get_host_capabilities"}' | head -c 800
echo

echo "=== app__startup_bootstrap_snapshot_get ==="
curl -s -X POST http://127.0.0.1:8791/api/command -H "$AUTH" -H "$JSON" \
  -d '{"command":"app__startup_bootstrap_snapshot_get"}' | head -c 400
echo

echo "=== unavailable command (expect 501) ==="
curl -s -w "\nhttp=%{http_code}\n" -X POST http://127.0.0.1:8791/api/command -H "$AUTH" -H "$JSON" \
  -d '{"command":"app__window_minimize"}'

echo "=== auth saved snapshot ==="
curl -s -X POST http://127.0.0.1:8791/api/command -H "$AUTH" -H "$JSON" \
  -d '{"command":"app__vrchat_auth_saved_snapshot_get"}' | head -c 400
echo

echo "=== friend log current (no session) ==="
curl -s -w "\nhttp=%{http_code}\n" -X POST http://127.0.0.1:8791/api/command -H "$AUTH" -H "$JSON" \
  -d '{"command":"app__friend_log_current_list"}' | head -c 400

echo "=== static fallback, no auth (expect 404, no static dir) ==="
curl -s -o /dev/null -w "%{http_code}\n" http://127.0.0.1:8791/

echo "=== SPA route, no auth (expect 404, no static dir) ==="
curl -s -o /dev/null -w "%{http_code}\n" http://127.0.0.1:8791/friends

echo "=== /media with no credentials (expect 401) ==="
curl -s -o /dev/null -w "%{http_code}\n" \
  "http://127.0.0.1:8791/media/asset/%2Fetc%2Fpasswd"

echo "=== /api/events with no credentials (expect 401) ==="
curl -s -o /dev/null -w "%{http_code}\n" http://127.0.0.1:8791/api/events

echo "=== app__database_upgrade_preflight ==="
curl -s -w "\nhttp=%{http_code}\n" -X POST http://127.0.0.1:8791/api/command -H "$AUTH" -H "$JSON" \
  -d '{"command":"app__database_upgrade_preflight"}' | head -c 500

echo "=== app__database_upgrade_progress ==="
curl -s -w "\nhttp=%{http_code}\n" -X POST http://127.0.0.1:8791/api/command -H "$AUTH" -H "$JSON" \
  -d '{"command":"app__database_upgrade_progress"}' | head -c 300

echo "=== app__database_upgrade_failure_log_path ==="
curl -s -w "\nhttp=%{http_code}\n" -X POST http://127.0.0.1:8791/api/command -H "$AUTH" -H "$JSON" \
  -d '{"command":"app__database_upgrade_failure_log_path"}' | head -c 300

echo "=== app__database_upgrade_run (expect current, no work) ==="
curl -s -w "\nhttp=%{http_code}\n" -X POST http://127.0.0.1:8791/api/command -H "$AUTH" -H "$JSON" \
  -d '{"command":"app__database_upgrade_run"}' | head -c 400

echo "=== app__database_upgrade_start_fresh (expect error, nothing to recover) ==="
curl -s -w "\nhttp=%{http_code}\n" -X POST http://127.0.0.1:8791/api/command -H "$AUTH" -H "$JSON" \
  -d '{"command":"app__database_upgrade_start_fresh"}' | head -c 400

echo "=== app__get_legacy_vrcx_migration_status ==="
curl -s -w "\nhttp=%{http_code}\n" -X POST http://127.0.0.1:8791/api/command -H "$AUTH" -H "$JSON" \
  -d '{"command":"app__get_legacy_vrcx_migration_status"}' | head -c 400

echo "=== app__is_legacy_vrcx_running (expect false) ==="
curl -s -w "\nhttp=%{http_code}\n" -X POST http://127.0.0.1:8791/api/command -H "$AUTH" -H "$JSON" \
  -d '{"command":"app__is_legacy_vrcx_running"}' | head -c 200

echo "=== app__runtime_background_job_record ==="
curl -s -w "\nhttp=%{http_code}\n" -X POST http://127.0.0.1:8791/api/command -H "$AUTH" -H "$JSON" \
  -d '{"command":"app__runtime_background_job_record","args":{"input":{"name":"startupMaintenance","status":"running","detail":"smoke"}}}' | head -c 200

echo "=== app__open_link / app__open_vrcx_app_data_folder ==="
curl -s -w " http=%{http_code}\n" -X POST http://127.0.0.1:8791/api/command -H "$AUTH" -H "$JSON" \
  -d '{"command":"app__open_link","args":{"url":"https://example.com"}}'
curl -s -w " http=%{http_code}\n" -X POST http://127.0.0.1:8791/api/command -H "$AUTH" -H "$JSON" \
  -d '{"command":"app__open_vrcx_app_data_folder"}'

echo "=== /media outside the profile (expect 404) ==="
curl -s -o /dev/null -w "%{http_code}\n" -H "$AUTH" \
  "http://127.0.0.1:8791/media/asset/%2Fetc%2Fpasswd"

echo "=== /media with a query token but no header (expect 404, path not allowed) ==="
curl -s -o /dev/null -w "%{http_code}\n" \
  "http://127.0.0.1:8791/media/asset/%2Fetc%2Fpasswd?token=$VRCX0_WEB_TOKEN"

echo "=== /media with a wrong query token (expect 401) ==="
curl -s -o /dev/null -w "%{http_code}\n" \
  "http://127.0.0.1:8791/media/asset/%2Fetc%2Fpasswd?token=wrong"

kill "$PID" 2>/dev/null
sleep 1
echo "=== log tail ==="
tail -30 /tmp/vrcx-0-web.log
