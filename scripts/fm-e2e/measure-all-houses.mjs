// What the houses of all Gebiete cost (FEATURES.md N9), in a city of 100 Gebiete (`?stadt`) with the CPU slowed four times: switching them
// on where about 30 Gebiete with 12,000 houses are on the screen, resting, a mark, and moving on. Needs dist-fm.
//   node scripts/fm-e2e/measure-all-houses.mjs        prints the numbers and fails past the limits below
import assert from 'node:assert/strict';
import { launch, median } from './probe.mjs';

/** No task of the main thread may be so long that the app feels stuck (ms); a mark costs hardly more than without them (script time, ms). */
const BLOCK_MS = 250, MARK_MORE_MS = 40, IDLE_SCRIPT = 2;
const MARKS = 6;

const { open, close } = await launch();
const { page, cdp, errors } = await open('Leitung der Aktion', '?debug&stadt&allein');
await cdp.send('Performance.enable');
const metrics = async () => Object.fromEntries((await cdp.send('Performance.getMetrics')).metrics.map((m) => [m.name, m.value]));
const gebiete = () => page.evaluate(() => new Set(['houses', 'dots'].flatMap((l) => window.__fmMap.querySourceFeatures('fm-field', { sourceLayer: l })).map((f) => Math.floor(f.id / 2 ** 20))).size);
const jump = (zoom, by = 0) => page.evaluate(([zoom, by]) => { const m = window.__fmMap; const c = m.getCenter(); m.jumpTo({ zoom, center: [c.lng + by, c.lat] }); }, [zoom, by]);
/** What `f` costs until `there` holds: how long, and the longest task meanwhile. */
async function cost(what, f, there) {
  const from = await page.evaluate(() => performance.now());
  await f();
  for (let i = 0; !(await there()); i++) { assert.ok(i < 400, `${what}: only ${await gebiete()} Gebiete came`); await page.waitForTimeout(50); }
  const ms = (await page.evaluate(() => performance.now())) - from;
  await page.waitForTimeout(1000);
  const block = await page.evaluate((from) => Math.max(0, ...window.__long.filter((l) => l.at >= from).map((l) => l.ms)), from);
  console.log(`${what}: there after ${ms.toFixed(0)} ms, longest task ${block.toFixed(0)} ms`);
  return block;
}
async function marks() {
  const costs = [];
  for (let i = 0; i < MARKS; i++) {
    const house = await page.evaluate(() => {
      const m = window.__fmMap; const c = m.getCanvas().getBoundingClientRect(); const mid = m.project(m.getCenter());
      const on = Array.from({ length: 100 }, (_, i) => `stadt-${i + 1}`).find((id) => m.getFeatureState({ source: 'fm-areas', id }).on);
      const ring = m.getSource('fm-areas').serialize().data.features.find((f) => f.properties.key === on).geometry.coordinates[0]; const [xs, ys] = [0, 1].map((k) => ring.map((p) => p[k]));
      const all = window.__field.all('houses').filter((f) => !f.s).map((f) => { const r = f.geometry.coordinates[0]; const at = [(r[0][0] + r[2][0]) / 2, (r[0][1] + r[2][1]) / 2]; return { at, p: m.project(at) }; });
      const free = all.filter(({ at, p }) => at[0] > Math.min(...xs) && at[0] < Math.max(...xs) && at[1] > Math.min(...ys) && at[1] < Math.max(...ys) && document.elementFromPoint(c.x + p.x, c.y + p.y) === m.getCanvas());
      free.sort((a, b) => Math.hypot(a.p.x - mid.x, a.p.y - mid.y) - Math.hypot(b.p.x - mid.x, b.p.y - mid.y));
      return free[0] && [c.x + free[0].p.x, c.y + free[0].p.y];
    });
    assert.ok(house, 'an open house to tap');
    const a = await metrics();
    await page.mouse.click(...house);
    // (the beat of the try-out server is 1.5 s: the mark goes out, is stored and comes back)
    await page.waitForTimeout(3200);
    costs.push(((await metrics()).ScriptDuration - a.ScriptDuration) * 1000);
  }
  return median(costs);
}

// a mark without them
const [x, y] = await page.evaluate(() => { const c = window.__fmMap.getCanvas().getBoundingClientRect(); return [c.x + c.width / 2 + 6, c.y + c.height / 2 + 6]; });
await page.mouse.click(x, y);
await page.getByRole('button', { name: /Hier verteilen|Häuser ansehen/ }).first().click();
await page.waitForSelector('.bench');
await page.waitForTimeout(2000);
await jump(16.6);
await page.waitForTimeout(1500);
const alone = await marks();

const blocks = [];
await jump(13.2);
await page.waitForTimeout(1500);
blocks.push(await cost('switched on', () => page.getByRole('button', { name: 'Häuser aller Gebiete zeigen' }).click(), async () => (await gebiete()) >= 24));
const held = await page.evaluate(() => JSON.parse(window.__fmDiag()).probes.engine);
await page.waitForTimeout(1500);
const [a, , b] = [await metrics(), await page.waitForTimeout(5000), await metrics()];
const idle = ((b.ScriptDuration - a.ScriptDuration) / (b.Timestamp - a.Timestamp)) * 100;
console.log(`${held.gebiete_held} Gebiete with ${held.houses} houses, 5 s untouched: scripts ${idle.toFixed(1)} %`);
await jump(16.6);
await page.waitForTimeout(1500);
const all = await marks();
console.log(`a mark, until it is stored: scripts ${alone.toFixed(0)} ms with one Gebiet shown, ${all.toFixed(0)} ms with all`);
await jump(14.5);
await page.waitForTimeout(1000);
blocks.push(await cost('moved on by a screen', () => jump(14.5, 0.02), async () => (await gebiete()) >= 8));
await close();

assert.equal(errors.length, 0, errors.join(' | '));
assert.ok(held.houses > 10000, `enough houses to say something (${held.houses})`);
assert.ok(idle <= IDLE_SCRIPT, `scripts took ${idle.toFixed(1)} % of the time while nothing happened`);
assert.ok(all - alone <= MARK_MORE_MS, `a mark takes ${(all - alone).toFixed(0)} ms more with all houses shown`);
assert.ok(Math.max(...blocks) <= BLOCK_MS, `a task of ${Math.max(...blocks).toFixed(0)} ms while the houses came`);
