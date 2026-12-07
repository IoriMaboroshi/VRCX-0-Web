#!/bin/sh
# Container entrypoint for the VRCX-0 web host.
#
# The host itself creates VRCX0_WEB_TOKEN_FILE when it does not exist yet, so
# there is nothing to prepare here; this script only exists to give the image a
# stable entrypoint that forwards arguments.
set -eu

exec /usr/local/bin/vrcx-0-web "$@"
