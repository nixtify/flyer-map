// The handgrips measure-phones.mjs takes on the app, one by one, on a page whose processes are slowed (slow.mjs). Every time is taken
// inside the page, so the way to the test and back does not count.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { browserProcesses, journey, watchFrames } from './load.mjs';
import { openHouses, tapToColour, toOpenHouses } from './touch.mjs';
import { slow } from './slow.mjs';

const TAPS = 16, IDLE_MS = 5000, STEPS = 60;

/** Notes when the splash goes, and after the click on a persona when the map is made and when its Gebiete are drawn. */
function watchStart() {
  const t = (window.__start = {});
  const look = () => {
    const m = window.__fmMap;
    if (!t.loaded && document.body && !document.getElementById('splash')) t.loaded = performance.now();
    if (t.clicked && m) {
      t.made ??= performance.now();
      if (m.getLayer('areas-line') && m.queryRenderedFeatures({ layers: ['areas-line'] }).length) { t.drawn = performance.now(); return; }
    }
    requestAnimationFrame(look);
  };
  requestAnimationFrame(look);
  addEventListener('click', (e) => { t.clicked ??= e.timeStamp; }, { capture: true });
}

/** What moving the camera to and fro around where it stands costs, one step a frame. */
export async function pan(page, zoom, reach) {
  await watchFrames(page);
  // (journey() reads what countGl counts; nothing is counted here, the counting would cost time of its own)
  await page.evaluate(() => { window.__gl ??= { calls: 0, vertices: 0, bytes: 0 }; });
  const [lng, lat] = await page.evaluate((zoom) => { const m = window.__fmMap; m.jumpTo({ zoom }); return m.getCenter().toArray(); }, zoom);
  await page.waitForTimeout(1500);
  const path = Array.from({ length: STEPS }, (_, i) => { const s = Math.sin((i / STEPS) * 2 * Math.PI); return [lng + s * reach, lat + s * reach * 0.4, zoom]; });
  const r = await journey(page, path);
  return { fps: 1000 / r.gapP50, gap95: r.gapP95, script: r.scriptMs, gpu: r.gpuMs };
}

/** Memory of the largest page process in MB: everything, workers and WebAssembly included, shared pages counted in part (PSS). */
const processMb = () => Math.max(...browserProcesses().pages.map((pid) => {
  try { return Number(/^Pss:\s+(\d+)/m.exec(readFileSync(`/proc/${pid}/smaps_rollup`, 'utf8'))[1]) / 1024; } catch { return 0; }
}));

/** Frames the map draws while nobody touches it, and what JavaScript holds then (main thread; its buffers, wasm included, apart). */
export async function rest(page, cdp) {
  await watchFrames(page);
  await page.waitForTimeout(2500);
  const frames = await page.evaluate(async (ms) => { window.__frames = []; await new Promise((ok) => setTimeout(ok, ms)); return window.__frames.length; }, IDLE_MS);
  await cdp.send('HeapProfiler.collectGarbage');
  const heap = await cdp.send('Runtime.getHeapUsage');
  return { frames, heapMb: heap.usedSize / 1048576, buffersMb: (heap.backingStorageSize ?? 0) / 1048576, processMb: processMb() };
}

/** One run through the try-out Aktion on a new phone slowed `times` times from before the app is asked for. */
export async function tryOut({ fresh, base }, times) {
  const { context, page, errors } = await fresh();
  await page.addInitScript(watchStart);
  // a first document of the same origin, so that the process to slow down is there before the app
  await page.goto(`${base}icon.svg`);
  const pids = browserProcesses().pages;
  const release = await slow(times);
  try {
    const cdp = await context.newCDPSession(page);
    await page.goto(`${base}?debug&allein`);
    await page.waitForSelector('#splash', { state: 'detached', timeout: 120000 });
    await page.getByText('Mitglied', { exact: true }).first().click();
    await page.waitForFunction(() => window.__start.drawn, null, { timeout: 120000 });
    const t = await page.evaluate(() => window.__start);
    const out = { load: t.loaded, invent: t.made - t.clicked, draw: t.drawn - t.made, start: t.loaded + t.drawn - t.clicked };

    await page.waitForTimeout(1500);
    const [x, y] = await page.evaluate(() => {
      const m = window.__fmMap; const c = m.getCanvas().getBoundingClientRect();
      const ring = m.querySourceFeatures('fm-areas').find((f) => f.properties.key === 'nordstadt').geometry.coordinates[0];
      const xs = ring.map((p) => m.project(p));
      return [c.x + xs.reduce((a, p) => a + p.x, 0) / xs.length, c.y + xs.reduce((a, p) => a + p.y, 0) / xs.length];
    });
    await page.mouse.click(x, y);
    const button = page.getByRole('button', { name: /Hier verteilen|Häuser ansehen/ }).first();
    await button.waitFor({ timeout: 60000 });
    await page.waitForTimeout(500);
    await page.evaluate(() => {
      const there = () => window.__field.all('houses').length + window.__field.all('dots').length;
      if (there()) throw new Error('houses are there before the Gebiet is opened');
      window.__houses = null;
      addEventListener('click', (e) => {
        const look = () => (there() ? requestAnimationFrame(() => { window.__houses = performance.now() - e.timeStamp; }) : requestAnimationFrame(look));
        look();
      }, { once: true, capture: true });
    });
    await button.click();
    await page.waitForFunction(() => window.__houses !== null, null, { timeout: 120000 });
    out.open = await page.evaluate(() => window.__houses);

    await page.waitForTimeout(1500);
    await toOpenHouses(page);
    await page.waitForTimeout(2000);
    // asked anew before each tap: the house tapped last is not open any more
    const taps = [];
    for (let moves = 0; taps.length < TAPS && moves < 4; ) {
      const [h] = await openHouses(page);
      if (!h) { moves++; await toOpenHouses(page); await page.waitForTimeout(2000); continue; }
      taps.push(await tapToColour(page, h));
      await page.waitForTimeout(300);
    }
    assert.ok(taps.length >= 12, `only ${taps.length} open houses to tap`);
    out.tapMedian = [...taps].sort((a, b) => a - b)[Math.floor(taps.length / 2)];
    out.tapWorst = Math.max(...taps);
    out.taps = taps.length;

    const there = await pan(page, 16.6, 0.0015);
    Object.assign(out, there, await rest(page, cdp));
    assert.ok(browserProcesses().pages.every((p) => pids.includes(p)), 'the app moved to a process that is not slowed');
    assert.equal(errors.length, 0, errors.join(' | '));
    return out;
  } finally {
    release();
    await context.close();
  }
}
