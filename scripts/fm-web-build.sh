#!/usr/bin/env bash
# Builds the Flyer Map 7 web app (fm/crates/fm-app) into dist-fm/ without a Node bundler:
#   cargo (wasm32) -> wasm-bindgen --target web -> index.html, one app.css (the @imports of style/app.css in order), MapLibre as it is.
#   scripts/fm-web-build.sh            debug build (fast, large)
#   scripts/fm-web-build.sh --release  release build, optimised for size
# Then: node scripts/fm-web-serve.mjs  (http://localhost:8170)
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
WS="$ROOT/fm"
CRATE="$WS/crates/fm-app"
OUT="${FM_WEB_OUT:-$ROOT/dist-fm}"
# its own target directory: the flags differ from the native build's, so the two never rebuild each other
export CARGO_TARGET_DIR="${FM_WASM_TARGET_DIR:-$WS/target/wasm}"
# Leptos: views with erased types make the WebAssembly smaller and the build faster
export RUSTFLAGS="--cfg erase_components ${RUSTFLAGS:-}"
PROFILE=debug; FLAG=()
[ "${1:-}" = "--release" ] && { PROFILE=web; FLAG=(--profile web); }

# The wasm-bindgen CLI must be the version of the crate in Cargo.lock.
WANT=$(grep -A1 'name = "wasm-bindgen"$' "$WS/Cargo.lock" | sed -n 's/version = "\(.*\)"/\1/p' | head -1)
HAVE=$(wasm-bindgen --version 2>/dev/null | awk '{print $2}' || true)
[ "$WANT" = "$HAVE" ] || { echo "wasm-bindgen CLI '$HAVE' does not match the crate $WANT: cargo install wasm-bindgen-cli --locked --version $WANT"; exit 1; }

# What the app says about itself (settings, diagnostics): the number of the deploy run (GitHub Actions; empty on a developer's machine),
# the commit and its date. Only values that stay the same between two builds of the same commit, so that nothing rebuilds for nothing.
# A pull request is built merged with main: its run names itself and its own commit (.github/workflows/pruefen.yml).
export FM_DEPLOY="${FM_DEPLOY:-${GITHUB_RUN_NUMBER:-}}"
export FM_COMMIT="${FM_COMMIT:-$(git -C "$ROOT" rev-parse --short HEAD 2>/dev/null || echo unbekannt)}"
export FM_COMMITTED="$(git -C "$ROOT" log -1 --format=%cd --date=format:'%d.%m.%Y %H:%M' 2>/dev/null || true)"
(cd "$WS" && cargo build -p fm-app -p fm-derive --lib --target wasm32-unknown-unknown "${FLAG[@]}")
rm -rf "$OUT"; mkdir -p "$OUT/vendor"
wasm-bindgen --target web --no-typescript --out-dir "$OUT" "$CARGO_TARGET_DIR/wasm32-unknown-unknown/$PROFILE/fm_app.wasm"
# the background thread (web/derive-worker.js): only the derivation, its own small WebAssembly
wasm-bindgen --target web --no-typescript --out-dir "$OUT" "$CARGO_TARGET_DIR/wasm32-unknown-unknown/$PROFILE/fm_derive.wasm"

cp "$CRATE/web/"* "$OUT/"
# both links may be installed on one phone: the name under the icon tells them apart
if [ "${LINK:-stable}" = unstable ]; then
  sed -i 's/"name": "Flyer Map"/"name": "Flyer Map Unstable"/; s/"short_name": "Flyer Map"/"short_name": "FM Unstable"/' "$OUT/manifest.webmanifest"
  sed -i 's/<title>Flyer Map</<title>Flyer Map Unstable</' "$OUT/index.html"
  [ "$(grep -c Unstable "$OUT/manifest.webmanifest" "$OUT/index.html" | cut -d: -f2 | tr '\n' ' ')" = "2 1 " ] || { echo "the name of the app is not where it was"; exit 1; }
fi
grep -o "@import '[^']*'" "$CRATE/style/app.css" | sed "s/@import '\(.*\)'/\1/" | while read -r f; do cat "$CRATE/style/$f"; echo; done > "$OUT/app.css"

# MapLibre GL JS, used as it is (from node_modules after `npm ci`).
MAPLIBRE="$ROOT/node_modules/maplibre-gl/dist"
[ -f "$MAPLIBRE/maplibre-gl.mjs" ] || { echo "MapLibre is missing: run npm ci"; exit 1; }
for f in maplibre-gl.mjs maplibre-gl-shared.mjs maplibre-gl-worker.mjs; do cp "$MAPLIBRE/$f" "$OUT/vendor/$f"; done
cat "$MAPLIBRE/maplibre-gl.css" >> "$OUT/app.css"

node "$ROOT/scripts/fm-web-csp.mjs" "$OUT/index.html"

# the service worker last: it lists every file of the build
node "$ROOT/scripts/fm-web-sw.mjs" "$OUT" "$CRATE/web-sw/sw.js"

WASM="$OUT/fm_app_bg.wasm"
echo "dist-fm ($PROFILE): wasm $(wc -c < "$WASM") B raw, $(gzip -9 -c "$WASM" | wc -c) B gzip; derive $(gzip -9 -c "$OUT/fm_derive_bg.wasm" | wc -c) B gzip; js $(wc -c < "$OUT/fm_app.js") B; css $(wc -c < "$OUT/app.css") B"
