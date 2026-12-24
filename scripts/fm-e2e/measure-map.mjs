// What moving over a whole city costs when every house of it is on the map (39 000 houses, 96 000 street pieces): the load "Alles anzeigen"
// will bring. The app has no such view yet, so this lays the made-up city into the app's own sources and layers and marks 45 % of it.
// The same journeys, frame by frame, on every run. What the numbers are and why there is no frame rate among the limits: load.mjs.
//   node scripts/fm-e2e/measure-map.mjs           prints the numbers and fails past the limits below
//   DIST=/other/dist-fm/ REPORT=1 node …          another build (before and after), without the limits
//   OUT=/path/numbers.json                        writes them too
import assert from 'node:assert/strict';
import { writeFileSync } from 'node:fs';
import { launch } from './probe.mjs';
import { countGl, journey, watchFrames } from './load.mjs';

/** Vertices the graphics chip is given per frame on a phone's screen, at most (the same on every machine, about a fifth above what was
 * measured). Before street pieces were drawn once and without round ends: 1 300 000 at z14.5. */
const VERTICES = { 'z12.5': 255_000, 'z14.5': 180_000, 'z15.5': 48_000, 'z16.6': 29_000, zoom: 140_000 };
/** What the app itself computes after the map is let go, far out: script time in ms at full speed. */
const LET_GO_MS = 50;

const SIZE = process.env.SIZE ?? '390x844';
const { open, close } = await launch({ size: SIZE });
const { page, cdp, errors } = await open('Leitung der Aktion', '?debug', countGl);
await cdp.send('Emulation.setCPUThrottlingRate', { rate: 1 });
await cdp.send('Performance.enable');
await watchFrames(page);
// (a page function that returned the map would have Playwright copy all of it: braces, no value)
/** The city of `?stadt` (fm-local/src/city.rs): ten by ten Gebiete of nine by six blocks of 90 m from the corner of the made-up place. Laid
 * out here, because making it as an Aktion takes a minute that has nothing to do with the map. */
const at = (x, y) => [13 + (x * 90) / (Math.cos((51.2 * Math.PI) / 180) * 111320), 51.2 + (y * 90) / 110574];
const areas = Array.from({ length: 100 }, (_, i) => {
  const [x, y] = [(i % 10) * 9, Math.floor(i / 10) * 6];
  const color = ['#4f7cff', '#e8590c', '#12a37f', '#c2255c', '#7048e8'][i % 5];
  return { type: 'Feature', properties: { key: `stadt-${i}`, color, art: 'austeilen', on: 0 }, geometry: { type: 'Polygon', coordinates: [[at(x, y), at(x + 9, y), at(x + 9, y + 6), at(x, y + 6), at(x, y)]] } };
});
const box = [...at(0, 0), ...at(90, 60)];
const mid = at(45, 30);

// far out, let go of the map: what the app does then (once, as after a finger)
await page.evaluate(([c]) => { window.__fmMap.jumpTo({ center: c, zoom: 12.5 }); }, [mid]);
await page.waitForTimeout(700);
const scripts = async () => (await cdp.send('Performance.getMetrics')).metrics.find((m) => m.name === 'ScriptDuration').value * 1000;
const scriptsBefore = await scripts();
await page.evaluate(() => { window.__fmMap.jumpTo({ zoom: 12.6 }); });
await page.waitForTimeout(900);
const letGo = (await scripts()) - scriptsBefore;

const city = await page.evaluate(async ([areas, [w, s, e, n]]) => {
  const m = window.__fmMap; const { default: init, made_up, name_of, ground } = await import('/fm_derive.js'); await init();
  const inside = (p) => p[0] > w && p[0] < e && p[1] > s && p[1] < n;
  const feature = (key, type, coordinates) => ({ type: 'Feature', properties: { key }, geometry: { type, coordinates } });
  const houses = [], dots = [], streets = [];
  const pieces = [];
  for (let x = Math.floor(w / 0.03); x <= Math.floor(e / 0.03); x++) for (let y = Math.floor(s / 0.02); y <= Math.floor(n / 0.02); y++) pieces.push(made_up(x, y));
  const names = JSON.stringify(pieces.map((p) => name_of(p))); const bytes = new Uint8Array(await new Blob(pieces).arrayBuffer());
  const { field } = JSON.parse(ground(names, Uint32Array.from(pieces, (p) => p.length), bytes, JSON.stringify([[w, s], [e, s], [e, n], [w, n], [w, s]])));
  for (const h of field.houses) if (inside(h.at)) { houses.push(feature(h.key, 'Polygon', [h.ring])); dots.push(feature(h.key, 'Point', h.at)); }
  for (const t of field.streets) if (inside(t.line[0])) streets.push(feature(t.key, 'LineString', t.line));
  const from = performance.now(); const idle = new Promise((ok) => m.once('idle', ok));
  for (const [id, features] of [['fm-areas', areas], ['fm-houses', houses], ['fm-dots', dots], ['fm-streets', streets]]) m.getSource(id).setData({ type: 'FeatureCollection', features });
  houses.forEach((f, i) => { if (i % 100 < 45) for (const source of ['fm-houses', 'fm-dots']) m.setFeatureState({ source, id: f.properties.key }, { s: 1 }); });
  await idle;
  return { houses: houses.length, streets: streets.length, readyMs: Math.round(performance.now() - from) };
}, [areas, box]);

const line = (n, f) => Array.from({ length: n }, (_, i) => f(i / (n - 1)));
const pan = (z, d) => line(40, (t) => [mid[0] + (t - 0.5) * d, mid[1] + (t - 0.5) * d * 0.4, z]);
const paths = { 'z12.5': pan(12.5, 0.03), 'z14.5': pan(14.5, 0.012), 'z15.5': pan(15.5, 0.008), 'z16.6': pan(16.6, 0.004), zoom: line(70, (t) => [mid[0], mid[1], 12 + 5.5 * t]) };
const moving = {};
for (const [name, path] of Object.entries(paths)) {
  const [lng, lat, zoom] = path[0];
  await page.evaluate((to) => { window.__fmMap.jumpTo(to); }, { center: [lng, lat], zoom });
  await page.waitForTimeout(600);
  moving[name] = await journey(page, path);
}
await page.waitForTimeout(1500);
const idleFrames = await page.evaluate(async () => { window.__frames = []; await new Promise((ok) => setTimeout(ok, 3000)); return window.__frames.length; });
await cdp.send('HeapProfiler.collectGarbage');
const heapMb = Math.round((await cdp.send('Performance.getMetrics')).metrics.find((m) => m.name === 'JSHeapUsedSize').value / 1048576);
await close();

const out = { size: SIZE, ...city, letGo: Math.round(letGo), idleFrames, heapMb, moving };
console.log(`${city.houses} houses, ${city.streets} street pieces at ${SIZE}: on the map after ${city.readyMs} ms, memory of the main thread ${heapMb} MB`);
console.log(`untouched for 3 s: ${idleFrames} frames drawn; let go of the map far out: ${out.letGo} ms of script`);
console.table(Object.fromEntries(Object.entries(moving).map(([k, v]) => [k, { 'vertices/frame': v.vertices, 'draw calls': v.calls, 'KB sent': v.kbUp, 'graphics ms': v.gpuMs, 'script ms': v.scriptMs, 'script p95': v.scriptP95, 'page ms': v.pageMs }])));
if (process.env.OUT) writeFileSync(process.env.OUT, JSON.stringify(out, null, 1));
if (!process.env.REPORT) {
  assert.equal(SIZE, '390x844', 'the limits are those of the phone: another size only with REPORT=1');
  assert.equal(errors.length, 0, errors.join(' | '));
  assert.equal(idleFrames, 0, 'a map nobody touches draws nothing');
  assert.ok(letGo <= LET_GO_MS, `${out.letGo} ms of script after the map was let go`);
  for (const [k, most] of Object.entries(VERTICES)) assert.ok(moving[k].vertices <= most, `${k}: ${moving[k].vertices} vertices a frame, more than ${most}`);
}
