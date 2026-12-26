// The thin bridge between the app (Rust, src/map/bridge.rs) and MapLibre GL JS, which is used as it is. No app logic here: styles, layers and
// data come from Rust as JSON; this file calls MapLibre and hands back plain numbers. MapLibre is loaded on first use from vendor/.
import { tile } from './derive.js';

let ml = null;
/** Our own tiles are made anew with every `retile`: the addresses answered since the last one. */
let made = new Set();

export async function load() {
  if (!ml) {
    ml = await import(new URL('vendor/maplibre-gl.mjs', document.baseURI).href);
    // the tiles of our own houses and streets come from the background thread: fm://<z>/<x>/<y>
    ml.addProtocol('fm', async ({ url }) => {
      const [address, answered] = [url.slice('fm://'.length), made];
      // A tile that cannot be made is empty: one that failed MapLibre would never ask for again. The background thread that died with it
      // is heard of elsewhere (derive.js, `onLost`), and then every tile is made anew.
      const data = await tile(...address.split('/').map(Number)).catch(() => new ArrayBuffer(0));
      answered.add(address);
      return { data };
    });
  }
  return ml.getVersion ? ml.getVersion() : '';
}

export function create(container, style, lng, lat, zoom, bearing) {
  const map = new ml.Map({
    container, style: JSON.parse(style), center: [lng, lat], zoom, bearing, attributionControl: false, fadeDuration: 0, pitchWithRotate: false,
    maxPitch: 0, clickTolerance: 6, pixelRatio: Math.min(devicePixelRatio || 1, 2),
  });
  // marking is made of taps and strokes: tap-then-drag zoom is off (pinch and rotate stay)
  map.touchZoomRotate?._tapDragZoom?.disable?.();
  map.on('styleimagemissing', (e) => { if (!map.hasImage(e.id)) map.addImage(e.id, { width: 1, height: 1, data: new Uint8Array(4) }); });
  // a tile still on its way when the others were made anew: MapLibre keeps what it was given, so it is asked for again
  map.on('sourcedata', ({ tile, source, sourceId }) => {
    if (!tile || !source.tiles?.[0].startsWith('fm:')) return;
    const { z, x, y } = tile.tileID.canonical;
    if (!made.has(`${z}/${x}/${y}`)) map.refreshTiles(sourceId, [{ z, x, y }]);
  });
  if (location.search.includes('debug')) window.__fmMap = map;
  return map;
}

/** `style.load`, `idle`, `moveend`, `movestart`: cb(); `click`: cb(x, y). */
export function on(map, name, cb) {
  if (name === 'click') map.on('click', (e) => cb(e.point.x, e.point.y));
  else map.on(name, () => cb());
}

/** For the diagnostics: what the map holds (layers, sources, loaded tiles must not grow with use), its version and zoom. */
export function stats(map) {
  const style = map.getStyle ? map.getStyle() : null;
  let tiles = 0;
  try {
    for (const m of Object.values(map.style.tileManagers || map.style.sourceCaches || {})) {
      const held = m._inViewTiles || m._tiles || {};
      tiles += typeof held.getAllTiles === 'function' ? held.getAllTiles().length : held instanceof Map ? held.size : Object.keys(held._tiles || held).length;
    }
  } catch { tiles = -1; }
  return { layers: style ? style.layers.length : 0, sources: style ? Object.keys(style.sources).length : 0, tiles, zoom: Math.round(map.getZoom() * 10) / 10, version: ml && ml.getVersion ? ml.getVersion() : '', loaded: map.isStyleLoaded() };
}

/** Map faults and lost graphics, for the diagnostics: cb(kind) with no details (they can hold addresses). */
export function watchFaults(map, cb) {
  map.on('error', () => cb('error'));
  map.getCanvas().addEventListener('webglcontextlost', () => { if (!over.has(map)) cb('context-lost'); });
  map.getCanvas().addEventListener('webglcontextrestored', () => cb('context-restored'));
}

/** The base map under ours on or off: every layer of a source that is not ours (ours start with "fm-"). */
export function basemap(map, on) {
  const style = map.getStyle();
  if (!style) return;
  for (const l of style.layers) {
    if (l.source && !l.source.startsWith('fm-')) map.setLayoutProperty(l.id, 'visibility', on ? 'visible' : 'none');
  }
}

/** A whole other style (its sources, layers, icons and letters) under ours: above our ground, below everything our sources draw. */
export function addBasemap(map, json) {
  const style = JSON.parse(json);
  const above = map.getStyle().layers.find((l) => l.source?.startsWith('fm-'))?.id;
  if (style.glyphs) map.setGlyphs(style.glyphs);
  if (style.sprite) map.setSprite(style.sprite);
  for (const [id, source] of Object.entries(style.sources)) if (!map.getSource(id)) map.addSource(id, source);
  for (const layer of style.layers) if (!map.getLayer(layer.id)) map.addLayer(layer, above);
}

export function setStyle(map, style) { map.setStyle(JSON.parse(style)); }
export function ready(map) { return !!map.isStyleLoaded() && !!map.getSource('fm-areas'); }
export function addSource(map, id, json) { if (!map.getSource(id)) map.addSource(id, JSON.parse(json)); }
export function addLayer(map, json) { const l = JSON.parse(json); if (!map.getLayer(l.id)) map.addLayer(l); }
export function setData(map, id, json) { map.getSource(id)?.setData(JSON.parse(json)); }

/** Have the tiles of a source made again. */
export function retile(map, source) {
  made = new Set();
  const s = map.getSource(source);
  // (a source just added knows its address a moment later, and asks for its tiles then)
  if (s?.tiles) s.setTiles(s.tiles);
}
/** Which features of a layer are drawn (JSON); all of them with `null`. */
export function setFilter(map, layer, json) { if (map.getLayer(layer)) map.setFilter(layer, JSON.parse(json)); }

/** Feature-state `name = value` for the features `ids` in a layer of the tiles of a source. */
export function setState(map, source, sourceLayer, ids, name, value) {
  if (!map.getSource(source)) return;
  for (const id of ids) map.setFeatureState({ source, sourceLayer, id }, { [name]: value });
}
export function clearState(map, source, sourceLayer) { if (map.getSource(source)) map.removeFeatureState({ source, sourceLayer }); }

/** Feature-state for the feature `key` of a GeoJSON source. */
export function tell(map, source, key, json) { if (map.getSource(source)) map.setFeatureState({ source, id: key }, JSON.parse(json)); }
/** Another value for one property of the feature `key` of a GeoJSON source: the others are not sent again. */
export function setProperty(map, source, key, name, value) {
  map.getSource(source)?.updateData({ update: [{ id: key, addOrUpdateProperties: [{ key: name, value }] }] });
}
export function setImage(map, name, image, ratio) {
  if (map.hasImage(name)) map.removeImage(name);
  map.addImage(name, image, { pixelRatio: ratio });
}

export function unproject(map, x, y) { const l = map.unproject([x, y]); return new Float64Array([l.lng, l.lat]); }
export function project(map, lng, lat) { const p = map.project([lng, lat]); return new Float64Array([p.x, p.y]); }
/** `[lng, lat, zoom, bearing]`. */
export function view(map) { const c = map.getCenter(); return new Float64Array([c.lng, c.lat, map.getZoom(), map.getBearing()]); }
/** Does the mouse move the map? Off while a stroke tool is in the hand (the mouse draws then). */
export function dragPan(map, on) {
  map.dragPan.enable();
  if (on) map.dragPan._mousePan.enable(); else map.dragPan._mousePan.disable();
}

/**
 * Do fingers move the map? Off only while a finger draws (taken by a stroke tool after resting); a second finger ends the drawing and turns
 * it back on (`strokes.rs`), so two fingers always move the map. MapLibre's touch pan asks `_shouldBePrevented` (its rule for cooperative
 * gestures) on every move.
 */
export function fingerPan(map, on) {
  const touch = map.dragPan._touchPan;
  if (on) delete touch._shouldBePrevented; else touch._shouldBePrevented = () => true;
}

export function zoomBy(map, delta) { map.zoomTo(map.getZoom() + delta, { duration: 200 }); }
export function resetNorth(map) { map.resetNorth({ duration: 300 }); }
export function fit(map, w, s, e, n, top, right, bottom, left, animate) {
  map.fitBounds([[w, s], [e, n]], { padding: { top, right, bottom, left }, duration: animate ? 600 : 0, maxZoom: 17.5 });
}
export function flyTo(map, lng, lat, zoom) { map.easeTo({ center: [lng, lat], zoom, duration: 500 }); }
/** The map is over: its picture memory on the graphics card is given back. */
export function remove(map) { over.add(map); map.remove(); }
const over = new WeakSet();
export function resize(map) { map.resize(); }
export function canvas(map) { return map.getCanvasContainer(); }
/** `[width, height]` of the map on screen (CSS pixels). */
export function size(map) { const c = map.getContainer(); return new Float64Array([c.clientWidth, c.clientHeight]); }
