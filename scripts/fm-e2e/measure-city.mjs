// What a whole city costs (100 Gebiete, about 40 000 houses, `?stadt`: nobody else works in it), in Chromium with the CPU slowed four times:
// what the app does while nobody touches it, what a mark costs, how long it takes to start and what it holds. The frame rate is not
// measured: here WebGL is drawn in software, which says nothing about a phone. Needs dist-fm (scripts/fm-web-build.sh --release).
//   node scripts/fm-e2e/measure-city.mjs          prints the numbers and fails past the limits below
//   OUT=/path/numbers.json                        writes them too
import assert from 'node:assert/strict';
import { writeFileSync } from 'node:fs';
import { launch, median } from './probe.mjs';

/** While nobody touches the app the map is not fed again, and the main thread rests (percent of the time it is busy with scripts). */
const IDLE_FEEDS = 0, IDLE_SCRIPT = 2;
/** A mark: only the houses' colours change, no source is fed again; script time at four times slower (ms, median), the
 * try-out server's own work included. Measured 80; it was 413 when every tick of the clock and every mark drew all Gebiete anew. */
const MARK_FEEDS = 0, MARK_MS = 200;
/** ... but the sign of the one Gebiet, when its percent moved: of about 400 houses at most every fourth mark does that. */
const MARK_SIGNS = 3;
/** While a finger draws with Wischen or Lasso, the stroke is on a canvas of its own: the map's ink layer is not fed (it was, with every step). */
const STROKE_INK_FEEDS = 0;
/** Searching all addresses of the city: script time for one key (ms, median). Measured 18; it was 737 when every key
 * read all addresses anew. */
const KEY_MS = 60;
const IDLE_S = 10, MARKS = 8, STEPS = 60;

const { open, close } = await launch();
const { page, cdp, errors, startMs } = await open('Leitung der Aktion', '?debug&stadt');
await cdp.send('Performance.enable');
const metrics = async () => Object.fromEntries((await cdp.send('Performance.getMetrics')).metrics.map((m) => [m.name, m.value]));

/** Counts, per source, how often the app hands the map new data. */
const countFeeds = () => page.evaluate(() => {
  const m = window.__fmMap; window.__feeds = {};
  for (const id of Object.keys(m.getStyle().sources).filter((s) => s.startsWith('fm-'))) {
    const source = m.getSource(id); const real = source.setData;
    source.setData = function (...a) { window.__feeds[id] = (window.__feeds[id] ?? 0) + 1; return real.apply(this, a); };
    const one = source.updateData;
    if (one) source.updateData = function (...a) { window.__signs += 1; return one.apply(this, a); };
  }
  window.__signs = 0;
});
const feeds = () => page.evaluate(() => { const f = window.__feeds; window.__feeds = {}; return f; });
const sum = (f) => Object.values(f).reduce((a, b) => a + b, 0);

async function idle(what) {
  await page.waitForTimeout(2500);
  await feeds();
  const a = await metrics();
  await page.waitForTimeout(IDLE_S * 1000);
  const b = await metrics();
  const share = (k) => ((b[k] - a[k]) / (b.Timestamp - a.Timestamp)) * 100;
  const out = { feeds: await feeds(), signs: await page.evaluate(() => window.__signs), script: +share('ScriptDuration').toFixed(1), busy: +share('TaskDuration').toFixed(1) };
  console.log(`${what}, ${IDLE_S} s untouched: map fed ${sum(out.feeds)} times ${JSON.stringify(out.feeds)}, scripts ${out.script} %, main thread ${out.busy} %`);
  return out;
}

await countFeeds();
const overview = await idle('whole city');

// open the Gebiet in the middle and work in it
const at = await page.evaluate(() => {
  const m = window.__fmMap; const c = m.getCanvas().getBoundingClientRect();
  const p = m.project(m.getCenter()); return [c.x + p.x + 6, c.y + p.y + 6];
});
await page.mouse.click(...at);
for (let n = 0; n < 2; n++) { await page.locator(':is(.sheet.open, .shell ~ .page)').getByRole('button', { name: 'Lauf starten' }).click(); await page.waitForTimeout(400); }
await page.waitForSelector('.bench');
await page.waitForFunction(() => window.__field.all('houses').length + window.__field.all('dots').length > 0, null, { timeout: 60000 });
await page.evaluate(() => window.__fmMap.jumpTo({ zoom: 16.6 }));
const working = await idle('a Gebiet open');

const houses = await page.evaluate(() => {
  const m = window.__fmMap; const c = m.getCanvas().getBoundingClientRect(); const out = [];
  for (const f of window.__field.all('houses')) {
    if (f.s) continue;
    const r = f.geometry.coordinates[0]; const p = m.project([(r[0][0] + r[2][0]) / 2, (r[0][1] + r[2][1]) / 2]);
    // a house under the buttons of the map cannot be tapped
    const free = document.elementFromPoint(c.x + p.x, c.y + p.y) === m.getCanvas();
    if (free && p.x > 40 && p.x < c.width - 40 && p.y > 140 && p.y < c.height - 140 && !out.some((o) => o.key === f.key)) out.push({ key: f.key, x: c.x + p.x, y: c.y + p.y });
  }
  return out;
});
assert.ok(houses.length > MARKS, `enough open houses on screen (${houses.length})`);
const costs = [];
await feeds();
for (const h of houses.slice(0, MARKS)) {
  const a = await metrics();
  await page.mouse.click(h.x, h.y);
  await page.waitForFunction((k) => window.__field.state('houses', k).s, h.key, { timeout: 10000 });
  // the beat of the try-out server is 1.5 s: with it the mark has gone out, been stored and come back
  await page.waitForTimeout(3200);
  costs.push(((await metrics()).ScriptDuration - a.ScriptDuration) * 1000);
}
const markFeeds = await feeds();
const markSigns = await page.evaluate(() => window.__signs);
const told = await page.evaluate(() => JSON.parse(window.__fmDiag()));
const mark = { ms: +median(costs).toFixed(0), worst: +Math.max(...costs).toFixed(0), feeds: markFeeds, signs: markSigns };
console.log(`a mark, until it is stored: scripts ${mark.ms} ms (worst ${mark.worst} ms), map fed ${sum(markFeeds)} times for ${MARKS} marks ${JSON.stringify(markFeeds)}, ${markSigns} signs changed`);

// the app's own numbers, which a phone puts in its report: the same thing seen from inside
const tap = told.histograms['map.tap_ms'];
console.log(`the app itself: a tap until its colour is on the screen ${Math.round(tap?.p50)} ms (${tap?.count} taps), map fed ${told.counters['map.fed']} times since the start`);
assert.equal(tap?.count, MARKS, 'every tap is timed once');
// a tap that only opens the house, and a status chosen there later: that is no answer to the tap
await page.locator('.bench-tool').click();
await page.getByRole('radio', { name: 'Ansehen' }).click();
const next = houses[MARKS];
await page.mouse.click(next.x, next.y);
await page.locator(':is(.sheet.open, .shell ~ .page)').getByRole('button', { name: 'Erledigt' }).or(page.locator(':is(.sheet.open, .shell ~ .page)').getByRole('radio', { name: 'Erledigt' })).first().click();
await page.waitForFunction((k) => window.__field.state('houses', k).s, next.key, { timeout: 10000 });
await page.waitForTimeout(500);
assert.equal(await page.evaluate(() => JSON.parse(window.__fmDiag()).histograms['map.tap_ms'].count), MARKS, 'a colour that did not come from a tap is not timed');

/** Draw STEPS steps around the middle of the map with one tool; what the map was fed and what the scripts took until the finger is lifted. */
async function stroke(tool) {
  await page.locator('.bench-tool').click();
  await page.getByRole('radio', { name: tool }).click();
  await page.waitForTimeout(800);
  const [x, y] = await page.evaluate(() => { const c = window.__fmMap.getCanvas().getBoundingClientRect(); return [c.x + c.width / 2, c.y + c.height / 2]; });
  const at = (i) => [x + 90 * Math.cos((i / STEPS) * 2 * Math.PI), y + 90 * Math.sin((i / STEPS) * 2 * Math.PI)];
  await page.mouse.move(...at(0));
  await page.mouse.down();
  await page.waitForTimeout(300);
  await feeds();
  const a = await metrics();
  for (let i = 1; i < STEPS; i++) await page.mouse.move(...at(i));
  await page.waitForTimeout(300);
  const b = await metrics();
  const out = { feeds: await feeds(), ms: Math.round((b.TaskDuration - a.TaskDuration) * 1000) };
  // else a tool that no longer takes hold would pass as one that costs nothing
  const drawn = await page.evaluate(() => { const c = document.querySelector('canvas.fm-ink'); return c.getContext('2d').getImageData(0, 0, c.width, c.height).data.some((v) => v > 0); });
  assert.ok(drawn, `${tool}: the stroke is on its canvas`);
  await page.mouse.up();
  await page.waitForTimeout(3200);
  console.log(`${tool}, ${STEPS} steps with the finger down: map fed ${sum(out.feeds)} times ${JSON.stringify(out.feeds)}, main thread ${out.ms} ms`);
  return out;
}
await page.keyboard.press('Escape');
const strokes = { Lasso: await stroke('Lasso'), Wischen: await stroke('Wischen') };

// the search over every address: with the first key the maps of all Gebiete are put together, then a key at a time
await page.keyboard.press('Escape');
const search = page.getByRole('searchbox', { name: 'Suchen oder Befehl' });
await search.click();
await page.keyboard.type('U');
await page.waitForFunction(() => JSON.parse(window.__fmDiag()).probes.engine.gebiete_held === 100, null, { timeout: 120000 });
await page.waitForTimeout(2000);
const keys = [];
for (const key of 'ferweg 12') {
  const a = await metrics();
  await page.keyboard.type(key);
  await page.waitForTimeout(1200);
  keys.push(((await metrics()).ScriptDuration - a.ScriptDuration) * 1000);
}
const results = await page.locator('.search-results li').allTextContents();
assert.ok(results.length === 8 && results.every((r) => r.startsWith('Uferweg 12')), `the address is found in every part of the city (${results.join(', ')})`);
const key = { ms: +median(keys).toFixed(0), worst: +Math.max(...keys).toFixed(0) };
console.log(`a key in the search over all addresses: scripts ${key.ms} ms (worst ${key.worst} ms)`);

await cdp.send('HeapProfiler.collectGarbage');
const heapMb = +((await metrics()).JSHeapUsedSize / 1048576).toFixed(0);
console.log(`start ${startMs.toFixed(0)} ms (the city is made in it: not the start of a real Aktion), JavaScript memory ${heapMb} MB`);
if (process.env.OUT) writeFileSync(process.env.OUT, JSON.stringify({ overview, working, mark, strokes, key, startMs: Math.round(startMs), heapMb }, null, 1));
await close();

assert.equal(errors.length, 0, errors.join(' | '));
for (const [what, i] of [['whole city', overview], ['a Gebiet open', working]]) {
  assert.ok(sum(i.feeds) <= IDLE_FEEDS, `${what}: the map was fed ${sum(i.feeds)} times while nothing happened`);
  assert.equal(i.signs, 0, `${what}: signs were changed while nothing happened`);
  assert.ok(i.script <= IDLE_SCRIPT, `${what}: scripts took ${i.script} % of the time while nothing happened`);
}
assert.ok(sum(markFeeds) <= MARK_FEEDS, `the map was fed ${sum(markFeeds)} times for ${MARKS} marks`);
assert.ok(markSigns <= MARK_SIGNS, `${markSigns} signs were changed for ${MARKS} marks in one Gebiet`);
assert.ok(mark.ms <= MARK_MS, `a mark took ${mark.ms} ms of script, more than ${MARK_MS} ms`);
assert.ok(key.ms <= KEY_MS, `a key in the search took ${key.ms} ms of script, more than ${KEY_MS} ms`);
for (const [tool, out] of Object.entries(strokes)) {
  assert.ok((out.feeds['fm-ink'] ?? 0) <= STROKE_INK_FEEDS, `${tool}: the ink layer was fed ${out.feeds['fm-ink']} times during one stroke`);
}
