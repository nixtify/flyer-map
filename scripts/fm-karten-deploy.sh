#!/usr/bin/env bash
# Ships prepared map (scripts/fm-karten-build.sh) as a Worker of its own that has nothing but these files: `<link>-karten`. It gets no address:
# only the Worker of the app reaches it, through the binding scripts/fm-edge-deploy.sh gives that one (from its next deployment on, the first time).
#   LINK=unstable scripts/fm-karten-deploy.sh <folder>
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
FOLDER="$(cd "${1:?the folder with the map}" && pwd)"
[ -d "$FOLDER/b" ] && [ -d "$FOLDER/s" ] || { echo "stopped: that is no prepared map"; exit 1; }
# shellcheck source=scripts/fm-edge-target.sh
source "$ROOT/scripts/fm-edge-target.sh"
WORK="$(mktemp -d)"; trap 'rm -rf "$WORK"' EXIT
cat > "$WORK/wrangler.toml" <<TOML
name = "$KARTEN"
compatibility_date = "2025-09-01"
workers_dev = false
preview_urls = false

[assets]
directory = "$FOLDER"
not_found_handling = "none"
TOML
# wrangler names every file it uploads, and the names say which places these are: its words stay here, but for the number of what went wrong
"$ROOT/node_modules/.bin/wrangler" deploy -c "$WORK/wrangler.toml" > "$WORK/log" 2>&1 < /dev/null || {
  CODES="$(grep -oE '\[code: [0-9]{1,6}\]' "$WORK/log" | sort -u | tr '\n' ' ' || true)"
  echo "not shipped, wrangler says: ${CODES:-no code (ship it from home to see why)}"; exit 1; }
THERE="$(karten_there)"
[ "$THERE" = yes ] || { echo "wrangler shipped, but Cloudflare does not list $KARTEN"; exit 1; }
# not how many files: whoever prepares the same cities at home could tell the place by it
echo "shipped: $KARTEN"
