// What moving over a whole city costs when every house of it is on the map (39 000 houses, 96 000 street pieces): the load "Alles anzeigen"
// will bring. The app has no such view yet, so this lays the made-up city out on the app's own background thread, marks 45 % of it and has the map draw it.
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
const mid = at(45, 30);

// far out, let go of the map: what the app does then (once, as after a finger)
await page.evaluate(([c]) => { window.__fmMap.jumpTo({ center: c, zoom: 12.5 }); }, [mid]);
await page.waitForTimeout(700);
const scripts = async () => (await cdp.send('Performance.getMetrics')).metrics.find((m) => m.name === 'ScriptDuration').value * 1000;
const scriptsBefore = await scripts();
await page.evaluate(() => { window.__fmMap.jumpTo({ zoom: 12.6 }); });
await page.waitForTimeout(900);
const letGo = (await scripts()) - scriptsBefore;

const cells = (r) => { const out = []; for (let x = Math.floor(r[0][0] / 0.03); x <= Math.floor(r[2][0] / 0.03); x++) for (let y = Math.floor(r[0][1] / 0.02); y <= Math.floor(r[2][1] / 0.02); y++) out.push([x, y]); return out; };
const city = await page.evaluate(async ([areas, wanted]) => {
  const m = window.__fmMap;
  // the app's own background thread: the module the app loaded, not a second one
  const work = await import(performance.getEntriesByType('resource').find((r) => r.name.endsWith('/derive.js')).name);
  const pieces = new Map();
  for (const [x, y] of wanted.flat()) if (!pieces.has(`${x},${y}`)) pieces.set(`${x},${y}`, await work.derive(null, x, y));
  let [houses, streets] = [0, 0]; const places = [];
  for (const [i, area] of areas.entries()) {
    const own = wanted[i].map((c) => pieces.get(c.join())); const place = 1000 + i;
    const { field } = JSON.parse(await work.ground(place, JSON.stringify(own.map((p) => p.name)), JSON.stringify(area.geometry.coordinates[0]), own.map((p) => p.bytes)));
    work.mark(place, Uint8Array.from(field.houses, (_, n) => (n % 100 < 45 ? 1 : 0)), new Uint8Array(field.streets.length));
    places.push(place); houses += field.houses.length; streets += field.streets.length;
  }
  const from = performance.now(); const idle = new Promise((ok) => m.once('idle', ok));
  m.getSource('fm-areas').setData({ type: 'FeatureCollection', features: areas });
  work.show(places);
  const field = m.getSource('fm-field'); field.setTiles(field.tiles);
  await idle;
  return { houses, streets, readyMs: Math.round(performance.now() - from) };
}, [areas, areas.map((a) => cells(a.geometry.coordinates[0]))]);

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
// (the others of the try-out go on marking: a Gebiet that is further by a percent is a reason to draw, so three seconds in which none was)
const idleFrames = await page.evaluate(async () => {
  const m = window.__fmMap; let moved = true; const real = m.setFeatureState;
  m.setFeatureState = function (...a) { moved = true; return real.apply(this, a); };
  for (let i = 0; i < 20 && moved; i++) { await new Promise((ok) => setTimeout(ok, 300)); moved = false; window.__frames = []; await new Promise((ok) => setTimeout(ok, 3000)); }
  if (moved) throw new Error('the others never rested for three seconds');
  return window.__frames.length;
});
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
