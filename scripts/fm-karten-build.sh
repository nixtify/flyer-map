#!/usr/bin/env bash
# Prepares the map of the places in KARTEN_ORTE and lays it into a folder, for scripts/fm-karten-deploy.sh. Needs no Cloudflare token, and
# fm-city built before (cargo build --release -p fm-city): code of others that runs while building does not see the places.
#   KARTEN_ORTE=… scripts/fm-karten-build.sh <folder>
# KARTEN_ORTE has one place a line: the address of an extract of OpenStreetMap (.osm.pbf), and after it, when only a part of it is wanted or it
# was cut along a border, the box: <west> <south> <east> <north>. BBBike cuts cities to a box, Geofabrik cuts regions along their border.
# The log of a run is public and the places say where a group works: nothing here prints an address, a box, a file name or a count of houses.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
OUT="${1:?the folder the map goes into}"
[ -n "${KARTEN_ORTE:-}" ] || { echo "KARTEN_ORTE is empty: no place to prepare"; exit 1; }
mkdir -p "$OUT"
OUT="$(cd "$OUT" && pwd)"
[ -z "$(ls -A "$OUT")" ] || { echo "stopped: the folder is not empty"; exit 1; }
WORK="$(mktemp -d)"; trap 'rm -rf "$WORK"' EXIT
MOST="${MOST:-$((600 * 1024 * 1024))}"
get() { curl -sfL --proto '=https' --proto-redir '=https' --retry 3 --max-time 1200 --max-filesize "$2" -o "$3" "$1" 2> /dev/null; }

# the MD5 the source gives for a file: next to it (Geofabrik) or in the list of its folder (BBBike)
sum_of() {
  if get "$1.md5" 65536 "$WORK/sum"; then awk 'NR == 1 { print $1 }' "$WORK/sum"
  elif get "${1%/*}/CHECKSUM.txt" 65536 "$WORK/sum"; then awk -v file="${1##*/}" '$2 == file { print $1 }' "$WORK/sum"; fi
}

FM_CITY="${FM_CITY:-${CARGO_TARGET_DIR:-$ROOT/fm/target}/release/fm-city}"
[ -x "$FM_CITY" ] || { echo "build it first: (cd fm && cargo build --release -p fm-city)"; exit 1; }
N=0
while read -r URL BOX; do
  [ -n "$URL" ] || continue
  N=$((N + 1))
  stop() { echo "place $N: $1"; exit 1; }
  get "$URL" "$MOST" "$WORK/extract" || stop "the extract does not load, or is larger than $((MOST / 1024 / 1024)) MB"
  # curl cannot refuse beforehand what does not say how large it is
  [ "$(stat -c %s "$WORK/extract")" -le "$MOST" ] || stop "the extract is larger than $((MOST / 1024 / 1024)) MB"
  SUM="$(sum_of "$URL")"
  [[ "$SUM" =~ ^[0-9a-f]{32}$ ]] || stop "the source gives no checksum"
  [ "$(md5sum < "$WORK/extract" | cut -d' ' -f1)" = "$SUM" ] || stop "the extract is not what its checksum says"
  # shellcheck disable=SC2086 # the four numbers of the box are four arguments
  "$FM_CITY" "$WORK/extract" "$OUT" $BOX > "$WORK/report" 2>&1 || stop "the extract cannot be prepared (run fm-city at home to see why)"
  echo "place $N: $(grep -xE 'map data of [0-9]{4}-[0-9]{2}-[0-9]{2}' "$WORK/report" || echo prepared)"
done <<< "$KARTEN_ORTE"
[ -n "$(ls -A "$OUT/s" 2> /dev/null)" ] || { echo "nothing was prepared: is a box outside its extract?"; exit 1; }
echo "$N places prepared"
