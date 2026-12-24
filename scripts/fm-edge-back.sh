#!/usr/bin/env bash
# Puts an earlier version of a link back, without building anything: Cloudflare keeps the last 100 versions with their files.
#   LINK=stable scripts/fm-edge-back.sh               the version before the current one
#   LINK=stable scripts/fm-edge-back.sh <commit|tag>  the version of that commit
# The data stays as it is (migrations only ever add, so an older Worker can read it). The next deploy puts the newest version there again.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
# shellcheck source=scripts/fm-edge-target.sh
source "$ROOT/scripts/fm-edge-target.sh"
WANTED="${1:-}"
# a tag or a branch by its commit; a commit this copy of the repository does not have (a pull request rewritten since) is taken as it is typed
[ -z "$WANTED" ] || WANTED="$(git -C "$ROOT" rev-parse --verify --quiet "$WANTED^{commit}" || echo "$WANTED")"
NAME="$NAME" API="$API" node "$ROOT/scripts/fm-edge-back.mjs" "$WANTED"
"$ROOT/scripts/fm-edge-live.sh" "https://$HOST"
