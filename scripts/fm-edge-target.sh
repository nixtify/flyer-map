# Sourced by fm-edge-deploy.sh, fm-edge-back.sh and fm-karten-deploy.sh: which of the two links is meant (LINK=stable, the default, or
# LINK=unstable), the Cloudflare account, and the address. Each link is a Worker of its own with its own D1 (…-db), its KV namespace
# (…-pieces) and, once shipped, its prepared map (…-karten, a Worker too); no other name can come out of here, so production (`flyer-map`),
# version 7 and the older instances are out of reach.
case "${LINK:=stable}" in
  stable) NAME=flyer-map-8 ;;
  unstable) NAME=flyer-map-8-unstable ;;
  *) echo "LINK is stable or unstable, not '$LINK'"; exit 1 ;;
esac
DB="$NAME-db" PIECES="$NAME-pieces" KARTEN="$NAME-karten"
export CLOUDFLARE_API_TOKEN="${CLOUDFLARE_API_TOKEN:-proxy-injected}"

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

# is there prepared map for this link (scripts/fm-karten-deploy.sh)? yes or no; it stops when Cloudflare does not say
karten_there() {
  case "$(cf "/accounts/$ACCOUNT/workers/scripts" | field "j.success ? j.result.some(w=>w.id==='$KARTEN') : null")" in
    true) echo yes ;;
    false) echo no ;;
    *) echo "stopped: the list of Workers cannot be read" >&2; return 1 ;;
  esac
}

# the workers.dev host decides where passkeys belong and which origin may call with cookies
SUB="$(cf "/accounts/$ACCOUNT/workers/subdomain" | field 'j.result && j.result.subdomain')"
[ -n "$SUB" ] || { echo "the account has no workers.dev subdomain yet: open Workers & Pages in the Cloudflare dashboard once and choose one"; exit 1; }
HOST="$NAME.$SUB.workers.dev"
