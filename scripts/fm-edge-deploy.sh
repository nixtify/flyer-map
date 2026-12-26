#!/usr/bin/env bash
# Deploys one of the two links on Cloudflare (scripts/fm-edge-target.sh): a Worker with its own D1, its own KV namespace for the pieces of map
# (R2 would need a payment method on the account) and one Durable Object per Aktion. It stops when a Worker of its name is there without the
# D1 that belongs to it.
#   SETUP_KEY_FILE=~/somewhere/setup-key scripts/fm-edge-deploy.sh     build, deploy, and the secrets once
#   SECRETS=skip scripts/fm-edge-deploy.sh                             build and deploy only (GitHub Actions: .github/workflows/deploy.yml)
#   SETUP_KEY_FILE=... SECRETS=only scripts/fm-edge-deploy.sh          the secrets only, once (where the setup key is to be kept)
#   LINK=unstable SECRETS=skip BUILT=<folder> scripts/fm-edge-deploy.sh   ships what another run has built (.github/workflows/unstable.yml)
# Needs a Cloudflare API token for wrangler (Workers Scripts, D1, Workers KV edit). The two secrets of the directory (SEAL_KEY, SETUP_KEY_SHA256)
# are made once and stay on Cloudflare; the setup key itself (to create the first Organisation) is written to $SETUP_KEY_FILE only,
# never printed and never into the repository. Without this script the app makes both on its first start and says where they go (SECRETS=skip).
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
CRATE="$ROOT/fm/crates/fm-edge"
W="$ROOT/node_modules/.bin/wrangler"
# SECRETS=skip leaves the two secrets alone (a CI run: the setup key must not end up in a log or on a runner); they are set from where the
# key is kept, with the same script and SECRETS=only.
SECRETS="${SECRETS:-set}"
[ "$SECRETS" = skip ] || SETUP_KEY_FILE="${SETUP_KEY_FILE:?where the setup key goes (outside the repository)}"
# shellcheck source=scripts/fm-edge-target.sh
source "$ROOT/scripts/fm-edge-target.sh"

# BUILT: a folder with `app` (dist-fm), `worker` (what worker-build made), `migrations`, and the full hash of their commit in `commit`.
# It is uploaded as it is and never bundled: a bundler follows the imports of code nobody has reviewed yet, and one of them could name a file
# of this machine or its environment, where the token is. A link in the folder would do the same.
UPLOAD=()
if [ -n "${BUILT:-}" ]; then
  BUILT="$(cd "$BUILT" && pwd)"
  [ -z "$(find "$BUILT" ! -type f ! -type d)" ] || { echo "stopped: $BUILT holds more than files and folders"; exit 1; }
  APP="$BUILT/app" WORKER="$BUILT/worker" MIGRATIONS="$BUILT/migrations" BUILD="" UPLOAD=(--no-bundle)
  COMMIT="$(grep -xE '[0-9a-f]{40}' "$BUILT/commit")" || { echo "stopped: $BUILT/commit names no commit"; exit 1; }
else
  APP="$ROOT/dist-fm" WORKER="$CRATE/build" MIGRATIONS="$ROOT/fm/crates/fm-directory/migrations"
  BUILD='[build]
command = "CARGO_PROFILE_RELEASE_STRIP=false worker-build --release"'
  COMMIT="$(git -C "$ROOT" rev-parse HEAD)"
  [ "$SECRETS" = only ] || "$ROOT/scripts/fm-web-build.sh" --release > /dev/null
fi

# D1: made once, then reused (only ever this name). A Worker without it was not made here.
DB_ID="$("$W" d1 list --json 2>/dev/null | node -e "let s='';process.stdin.on('data',d=>s+=d).on('end',()=>{const d=JSON.parse(s).find(x=>x.name==='$DB');console.log(d?d.uuid:'')})")"
if [ -z "$DB_ID" ]; then
  THERE="$(cf "/accounts/$ACCOUNT/workers/scripts" | field "j.success ? j.result.some(w=>w.id==='$NAME') : null")"
  [ "$THERE" = false ] || { echo "stopped: no D1 $DB, but a Worker $NAME is there already (or the list of Workers cannot be read)"; exit 1; }
  "$W" d1 create "$DB" > /dev/null
  DB_ID="$("$W" d1 list --json | node -e "let s='';process.stdin.on('data',d=>s+=d).on('end',()=>console.log(JSON.parse(s).find(x=>x.name==='$DB').uuid))")"
fi
# KV: made once, then reused (only ever this title)
kv_id() { "$W" kv namespace list 2>/dev/null | node -e "let s='';process.stdin.on('data',d=>s+=d).on('end',()=>{const n=JSON.parse(s).find(x=>x.title==='$PIECES');console.log(n?n.id:'')})"; }
KV_ID="$(kv_id)"
[ -n "$KV_ID" ] || { "$W" kv namespace create "$PIECES" > /dev/null; KV_ID="$(kv_id)"; }
[ -n "$KV_ID" ] || { echo "no KV namespace $PIECES"; exit 1; }

# prepared map, when it was shipped for this link: Cloudflare refuses a binding to a Worker that is not there
SERVICES="" THERE="$(karten_there)"
if [ "$THERE" = yes ]; then
  SERVICES="

[[services]]
binding = \"KARTEN\"
service = \"$KARTEN\""
fi

CONF="$CRATE/wrangler.deploy.toml"
cat > "$CONF" <<TOML
# made by scripts/fm-edge-deploy.sh; not committed
name = "$NAME"
main = "$WORKER/index.js"
compatibility_date = "2025-09-01"
workers_dev = true

$BUILD

[assets]
directory = "$APP"
not_found_handling = "single-page-application"
run_worker_first = ["/v6/*", "/v7/*"]

[vars]
RP_ID = "$HOST"
ORIGINS = "https://$HOST"

# once a day, at night in Germany (App::daily). A free account has five of these in all
[triggers]
crons = ["17 2 * * *"]

[[durable_objects.bindings]]
name = "AKTION"
class_name = "AktionObject"

[[migrations]]
tag = "v1"
new_sqlite_classes = ["AktionObject"]

[[d1_databases]]
binding = "DB"
database_name = "$DB"
database_id = "$DB_ID"
migrations_dir = "$MIGRATIONS"

[[kv_namespaces]]
binding = "PIECES"
id = "$KV_ID"$SERVICES
TOML

cd "$CRATE"
# the schema of the directory: wrangler keeps in the database which files it has applied and runs only the new ones (no terminal, no question:
# a "no" there would ship without the schema)
"$W" d1 migrations apply "$DB" -c "$CONF" --remote < /dev/null
# the tag is what scripts/fm-edge-back.sh finds this version by
[ "$SECRETS" = only ] || "$W" deploy -c "$CONF" "${UPLOAD[@]}" --tag "${COMMIT:0:12}" --message "$LINK ${COMMIT:0:12}"
# the secrets, each made once: a second SEAL_KEY would make every sealed second factor unreadable, so an unreadable list stops here
if [ "$SECRETS" != skip ]; then
  HAVE="$("$W" secret list -c "$CONF")" || { echo "stopped: cannot read the secrets of $NAME (deploy it once before SECRETS=only)"; exit 1; }
  if ! grep -q SEAL_KEY <<< "$HAVE"; then
    node -e "console.log(require('crypto').randomBytes(32).toString('base64url'))" | "$W" secret put SEAL_KEY -c "$CONF" > /dev/null
  fi
  if ! grep -q SETUP_KEY_SHA256 <<< "$HAVE"; then
    (umask 077; node -e "console.log(require('crypto').randomBytes(24).toString('base64url'))" > "$SETUP_KEY_FILE")
    printf '%s' "$(cat "$SETUP_KEY_FILE")" | sha256sum | cut -d' ' -f1 | "$W" secret put SETUP_KEY_SHA256 -c "$CONF" > /dev/null
    echo "setup key written to $SETUP_KEY_FILE"
  fi
fi
[ "$SECRETS" = only ] || {
  "$ROOT/scripts/fm-edge-live.sh" "https://$HOST" "$APP/sw.js"
  echo "deployed: https://$HOST (${COMMIT:0:12})"
}
