#!/usr/bin/env bash
# Builds Flyer Map 7 on Cloudflare (fm/crates/fm-edge) and runs it in workerd (wrangler dev: local D1 with the directory schema, a Durable
# Object with SQLite per Aktion, local KV), then the flow over real HTTP and WebSockets. Nothing leaves this machine.
#   scripts/fm-edge-local.sh
#   APP=built scripts/fm-edge-local.sh   with the app that lies in dist-fm already
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
CRATE="$ROOT/fm/crates/fm-edge"
WORK="${TMPDIR:-/tmp}/fm-edge-local"
PORT="${PORT:-8797}"
W="$ROOT/node_modules/.bin/wrangler"
SETUP_KEY="local-setup-key"
rm -rf "$WORK" && mkdir -p "$WORK"
if [ "${APP:-}" = built ]; then [ -f "$ROOT/dist-fm/index.html" ] || { echo "no app in dist-fm"; exit 1; }
else "$ROOT/scripts/fm-web-build.sh" --release > /dev/null; fi
# a piece of the made-up place, for the app flow
PIECE="$(cd "$ROOT/fm" && CARGO_TARGET_DIR="${FM_NATIVE_TARGET_DIR:-$ROOT/fm/target/native}" cargo run -q -p fm-maps --example piece -- 13.0 51.2005 "$WORK/piece.bin")"
# the made-up map source, standing in for Overpass when the app makes a map itself (no network)
(cd "$ROOT/fm" && CARGO_TARGET_DIR="${FM_NATIVE_TARGET_DIR:-$ROOT/fm/target/native}" cargo build -q -p fm-maps --example overpass)
OVERPASS_BIN="${FM_NATIVE_TARGET_DIR:-$ROOT/fm/target/native}/debug/examples/overpass"
# prepared map of the same place, served by a Worker of its own that has nothing but files
SHELF="$(cd "$ROOT/fm" && CARGO_TARGET_DIR="${FM_NATIVE_TARGET_DIR:-$ROOT/fm/target/native}" cargo run -q -p fm-city --example shelf -- "$WORK/karten")"
printf 'name = "flyer-map-local-karten"\ncompatibility_date = "2025-09-01"\n[assets]\ndirectory = "%s"\n' "$WORK/karten" > "$WORK/karten.toml"
cd "$CRATE"
SEAL_KEY="$(node -e "console.log(Buffer.alloc(32, 7).toString('base64url'))")"
SETUP_SHA="$(printf '%s' "$SETUP_KEY" | sha256sum | cut -d' ' -f1)"
DEV=""
stop() { [ -z "$DEV" ] || kill -- "-$DEV" 2>/dev/null || kill "$DEV" 2>/dev/null || true; }
trap stop EXIT
# An empty server of its own, started with the directory schema: serve <name> [more arguments for wrangler]
serve() {
  local state="$WORK/$1"
  shift
  for m in "$ROOT"/fm/crates/fm-directory/migrations/*.sql; do
    "$W" d1 execute DB -c wrangler.toml --local --persist-to "$state" --file "$m" > "$WORK/seed.log" 2>&1 || { cat "$WORK/seed.log"; exit 1; }
  done
  : > "$WORK/dev.log"
  setsid "$W" dev -c wrangler.toml --local --persist-to "$state" --port "$PORT" --ip 127.0.0.1 \
    --var RP_ID:localhost --var "ORIGINS:http://127.0.0.1:$PORT,http://localhost:$PORT" --var "SETUP_KEY_SHA256:$SETUP_SHA" --var "SEAL_KEY:$SEAL_KEY" "$@" >> "$WORK/dev.log" 2>&1 &
  DEV=$!
  for _ in $(seq 1 200); do grep -q "Ready on" "$WORK/dev.log" && break; sleep 2; done
  grep -q "Ready on" "$WORK/dev.log" || { echo "the server did not start:"; tail -30 "$WORK/dev.log"; exit 1; }
}
# the first setup, on a server as it ships: the setup key opens once
serve setup
BASE="http://127.0.0.1:$PORT" SETUP_KEY="$SETUP_KEY" NODE_PATH="$(npm root -g)" node "$ROOT/scripts/fm-e2e/setup-flow.mjs" || { echo "--- server log"; tail -40 "$WORK/dev.log"; exit 1; }
stop
wait "$DEV" 2>/dev/null || true
# the others with open sign-up: each makes an Organisation of its own
serve state -c "$WORK/karten.toml" --var OPEN_SIGNUP:1
D1_STATE="$WORK/state" BASE="http://127.0.0.1:$PORT" SETUP_KEY="$SETUP_KEY" SHELF="$SHELF" node "$ROOT/scripts/fm-e2e/edge-flow.mjs" || { echo "--- server log"; tail -40 "$WORK/dev.log"; exit 1; }
BASE="http://127.0.0.1:$PORT" SETUP_KEY="$SETUP_KEY" PIECE="$PIECE" PIECE_FILE="$WORK/piece.bin" NODE_PATH="$(npm root -g)" node "$ROOT/scripts/fm-e2e/update-flow.mjs" || { echo "--- server log"; tail -40 "$WORK/dev.log"; exit 1; }
BASE="http://127.0.0.1:$PORT" SETUP_KEY="$SETUP_KEY" PIECE="$PIECE" PIECE_FILE="$WORK/piece.bin" NODE_PATH="$(npm root -g)" node "$ROOT/scripts/fm-e2e/meldung-flow.mjs" || { echo "--- server log"; tail -40 "$WORK/dev.log"; exit 1; }
BASE="http://127.0.0.1:$PORT" SETUP_KEY="$SETUP_KEY" PIECE="$PIECE" PIECE_FILE="$WORK/piece.bin" NODE_PATH="$(npm root -g)" node "$ROOT/scripts/fm-e2e/tabs-flow.mjs" || { echo "--- server log"; tail -40 "$WORK/dev.log"; exit 1; }
OVERPASS_BIN="$OVERPASS_BIN" BASE="http://127.0.0.1:$PORT" SETUP_KEY="$SETUP_KEY" PIECE="$PIECE" PIECE_FILE="$WORK/piece.bin" NODE_PATH="$(npm root -g)" node "$ROOT/scripts/fm-e2e/alltag-flow.mjs" || { echo "--- server log"; tail -40 "$WORK/dev.log"; exit 1; }
# last: it ends the server on purpose, to see the app start without one
OVERPASS_BIN="$OVERPASS_BIN" SHELF="$SHELF" SERVER_PGID="$DEV" BASE="http://127.0.0.1:$PORT" SETUP_KEY="$SETUP_KEY" PIECE="$PIECE" PIECE_FILE="$WORK/piece.bin" NODE_PATH="$(npm root -g)" node "$ROOT/scripts/fm-e2e/app-flow.mjs" || { echo "--- server log"; tail -40 "$WORK/dev.log"; exit 1; }
# every block the Durable Object stored cost one row (journal.rs says so in the log when the platform counted more)
if grep "over budget" "$WORK/dev.log"; then echo "a stored block cost more than one row"; exit 1; fi
