#!/usr/bin/env bash
# Asks a link that was just changed whether it works: the app comes (and is the expected build), and a wrong password is refused with 401.
# The second needs the database and the platform's password hashing: where Cloudflare refuses the hashing, the answer is 503.
#   scripts/fm-edge-live.sh https://… [sw.js]     the file: the service worker of the build that should be there
set -euo pipefail
URL="$1" EXPECTED="${2:-}"
GOT="$(mktemp)"; trap 'rm -f "$GOT"' EXIT
app() { curl -sf --max-time 20 -o "$GOT" "$URL/sw.js" && { [ -z "$EXPECTED" ] || cmp -s "$GOT" "$EXPECTED"; }; }
password() {
  STATUS="$(curl -s --max-time 20 -o /dev/null -w '%{http_code}' -H 'content-type: application/json' -d '{"handle":"niemand-pruefung","password":"falsch-falsch-falsch"}' "$URL/v6/session/password" || true)"
  [ "$STATUS" = 401 ]
}
# a new version needs a moment until every place serves it
within_a_minute() { for _ in $(seq 1 12); do "$1" && return 0; sleep "${PAUSE:-5}"; done; return 1; }
within_a_minute app || { echo "$URL does not serve the expected app"; exit 1; }
within_a_minute password || { echo "$URL answers a wrong password with $STATUS instead of 401"; exit 1; }
echo "live: the app is there, a wrong password gets 401"
