#!/usr/bin/env bash
# Start the web host together with the built frontend.
#
#   npm run build:web            # build dist-web/
#   bash crates/host-web/run.sh  # serve it on http://127.0.0.1:8790
#
# Credentials are never stored in this file. Provide them through the
# environment, or drop them in the gitignored files next to it:
#
#   VRCX0_WEB_TOKEN        access token the browser must present.
#                          Falls back to crates/host-web/.web-token, then to a
#                          freshly generated token printed at startup.
#                          Set VRCX0_WEB_NO_TOKEN=1 to run without a token
#                          (only safe on a trusted network).
#   VRCX0_WEB_SECRETS_KEY  passphrase that encrypts the stored VRChat login.
#                          Falls back to crates/host-web/.web-secrets-key.
#                          Keep it stable: changing it invalidates the saved
#                          account and you will have to log in again.
#
# The token is handed to the host as VRCX0_WEB_TOKEN_FILE, never as an empty
# VRCX0_WEB_TOKEN: the host reads an empty variable as "open host", and only a
# token that came from a file is written back when the settings card rotates
# it, so a rotation survives a restart.
set -u
export PATH="$HOME/.cargo/bin:$PATH"
cd "$(dirname "$0")/../.."
HERE="$PWD/crates/host-web"

export VRCX0_WEB_PORT="${VRCX0_WEB_PORT:-8790}"
# 1 binds 0.0.0.0 so other devices on the LAN can reach the host. On Windows
# the host still needs a portproxy plus a firewall rule to be reachable.
export VRCX0_WEB_ALLOW_LAN="${VRCX0_WEB_ALLOW_LAN:-1}"
export VRCX0_WEB_STATIC_DIR="$PWD/dist-web"

# Keep the encrypted VRChat login readable across restarts.
if [ -z "${VRCX0_WEB_SECRETS_KEY:-}" ] && [ -f "$HERE/.web-secrets-key" ]; then
  VRCX0_WEB_SECRETS_KEY="$(cat "$HERE/.web-secrets-key")"
fi
export VRCX0_WEB_SECRETS_KEY="${VRCX0_WEB_SECRETS_KEY:-}"

# The browser needs this token to talk to the API.
if [ -z "${VRCX0_WEB_TOKEN:-}" ] && [ -z "${VRCX0_WEB_TOKEN_FILE:-}" ] &&
  [ -z "${VRCX0_WEB_NO_TOKEN:-}" ]; then
  if [ ! -f "$HERE/.web-token" ]; then
    (umask 077 && head -c 24 /dev/urandom | base64 >"$HERE/.web-token")
  fi
  export VRCX0_WEB_TOKEN_FILE="$HERE/.web-token"
fi

exec ./target/debug/vrcx-0-web
