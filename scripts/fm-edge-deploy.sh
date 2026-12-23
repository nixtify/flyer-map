#!/usr/bin/env bash
# Deploys `main` as its own Worker on Cloudflare: `flyer-map-8` with its own D1 (`flyer-map-8-db`), its own KV namespace for the pieces of
# map (`flyer-map-8-pieces`; R2 would need a payment method on the account) and one Durable Object per Aktion. Production (`flyer-map`),
# the older instances and version 7 (`flyer-map-7`) are other Workers with other databases: it never touches them, and it stops when a
# Worker of its name is there without the D1 that belongs to it.
#   SETUP_KEY_FILE=~/somewhere/setup-key scripts/fm-edge-deploy.sh     build, deploy, and the secrets once
#   SECRETS=skip scripts/fm-edge-deploy.sh                             build and deploy only (GitHub Actions: .github/workflows/deploy.yml)
#   SETUP_KEY_FILE=... SECRETS=only scripts/fm-edge-deploy.sh          the secrets only, once (where the setup key is to be kept)
# Needs a Cloudflare API token for wrangler (Workers Scripts, D1, Workers KV edit). The two secrets of the directory (SEAL_KEY, SETUP_KEY_SHA256)
# are made once and stay on Cloudflare; the setup key itself (to create the first Organisation) is written to $SETUP_KEY_FILE only,
# never printed and never into the repository.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
CRATE="$ROOT/fm/crates/fm-edge"
W="$ROOT/node_modules/.bin/wrangler"
NAME=flyer-map-8 DB=flyer-map-8-db PIECES=flyer-map-8-pieces
# SECRETS=skip leaves the two secrets alone (a CI run: the setup key must not end up in a log or on a runner); they are set from where the
# key is kept, with the same script and SECRETS=only.
SECRETS="${SECRETS:-set}"
[ "$SECRETS" = skip ] || SETUP_KEY_FILE="${SETUP_KEY_FILE:?where the setup key goes (outside the repository)}"
export CLOUDFLARE_API_TOKEN="${CLOUDFLARE_API_TOKEN:-proxy-injected}"

[ "$SECRETS" = only ] || "$ROOT/scripts/fm-web-build.sh" --release > /dev/null

API=https://api.cloudflare.com/client/v4
cf() { curl -s -H "Authorization: Bearer $CLOUDFLARE_API_TOKEN" "$API$1"; }
field() { node -e "let s='';process.stdin.on('data',d=>s+=d).on('end',()=>{try{const j=JSON.parse(s);const v=($1);console.log(v??'')}catch{console.log('')}})"; }

# the account: the one the token may use (CLOUDFLARE_ACCOUNT_ID chooses when it may use several); wrangler is told, so it never asks
if [ -z "${CLOUDFLARE_ACCOUNT_ID:-}" ]; then
  [ "$(cf /user/tokens/verify | field 'j.success')" = true ] || [ "$(cf /accounts | field 'j.success')" = true ] || {
    echo "Cloudflare does not take the API token: $(cf /accounts | field 'JSON.stringify(j.errors)')"; exit 1; }
  N="$(cf /accounts | field 'j.result.length')"
  [ "$N" = 1 ] || { echo "the token reaches $N accounts: set CLOUDFLARE_ACCOUNT_ID"; exit 1; }
  CLOUDFLARE_ACCOUNT_ID="$(cf /accounts | field 'j.result[0].id')"
fi
export CLOUDFLARE_ACCOUNT_ID
ACCOUNT="$CLOUDFLARE_ACCOUNT_ID"

# the workers.dev host decides where passkeys belong and which origin may call with cookies
SUB="$(cf "/accounts/$ACCOUNT/workers/subdomain" | field 'j.result && j.result.subdomain')"
[ -n "$SUB" ] || { echo "the account has no workers.dev subdomain yet: open Workers & Pages in the Cloudflare dashboard once and choose one"; exit 1; }
HOST="$NAME.$SUB.workers.dev"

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

CONF="$CRATE/wrangler.deploy.toml"
cat > "$CONF" <<TOML
# made by scripts/fm-edge-deploy.sh; not committed
name = "$NAME"
main = "build/index.js"
compatibility_date = "2025-09-01"
workers_dev = true

[build]
command = "CARGO_PROFILE_RELEASE_STRIP=false worker-build --release"

[assets]
directory = "../../../dist-fm"
not_found_handling = "single-page-application"
run_worker_first = ["/v6/*", "/v7/*"]

[vars]
RP_ID = "$HOST"
ORIGINS = "https://$HOST"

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
migrations_dir = "../fm-directory/migrations"

[[kv_namespaces]]
binding = "PIECES"
id = "$KV_ID"
TOML

cd "$CRATE"
# the schema of the directory: wrangler keeps in the database which files it has applied and runs only the new ones (no terminal, no question:
# a "no" there would ship without the schema)
"$W" d1 migrations apply "$DB" -c "$CONF" --remote < /dev/null
[ "$SECRETS" = only ] || "$W" deploy -c "$CONF"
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
[ "$SECRETS" = only ] || echo "deployed: https://$HOST"
