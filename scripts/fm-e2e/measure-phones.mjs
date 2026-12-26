// Flyer Map on a mid-range and on a weak phone, as far as a machine without a graphics chip can tell. THIS IS A SIMULATION, NOT A PHONE:
// - the browser's page processes (main thread and workers) get a fourth or a sixth of this machine's time (slow.mjs);
// - WebGL is drawn in software by a process that is not slowed, so frame times say what moving costs here, not on a phone's chip. Its CPU
//   time a frame is shown beside them. A screen of one pixel per point, as the other scripts use: at two (SCALE=2) the software drawing
//   alone takes longer than three frames;
// - the app comes from this machine (no network), and the try-out Aktion makes up its own map at the start (shown apart from the loading).
// Prints one table, each value the median of the runs with the lowest and highest, against the targets. A missed target does not fail: this
// is no gate. Needs dist-fm (scripts/fm-web-build.sh --release); a quiet machine, the load is printed.
//   node scripts/fm-e2e/measure-phones.mjs        RUNS=3, SCALE=1 (pixels per point of the screen), OUT=/path/numbers.json
import assert from 'node:assert/strict';
import { writeFileSync } from 'node:fs';
import { cpus, loadavg } from 'node:os';
import { launch, median } from './probe.mjs';
import { check, slow } from './slow.mjs';
import { pan, rest, tryOut } from './phone-journey.mjs';

const RUNS = Number(process.env.RUNS ?? 3), SCALE = Number(process.env.SCALE ?? 1), SIZE = '360x640';
const PHONES = [{ name: 'Mittelklasse', times: 4 }, { name: 'schwach', times: 6 }];
/** [key, what, unit, targets (mid-range, weak), the target is a lowest value] */
const ROWS = [
  ['load', 'App laden bis zur Auswahl', 'ms'],
  ['invent', 'Klick bis Karte angelegt (Probe erfindet)', 'ms'],
  ['draw', 'Karte angelegt bis Gebiete gezeichnet', 'ms'],
  ['start', 'Start gesamt, mit Erfinden', 'ms', [2000, 5000]],
  ['real', 'Start ohne "Klick bis Karte angelegt"', 'ms', [2000, 5000]],
  ['open', 'Gebiet öffnen bis Häuser da', 'ms'],
  ['tapMedian', 'Tipp bis Farbe, Median', 'ms'],
  ['tapWorst', 'Tipp bis Farbe, längster (Ziel: p95)', 'ms', [100, 150]],
  ['fps', 'Gebiet bewegen, Bilder/s (Median)', '/s', [50, 30], true],
  ['gap95', 'Gebiet bewegen, Bilddauer p95', 'ms', [33, 50]],
  ['cityFps', 'Stadt bewegen, Bilder/s (Median)', '/s', [50, 30], true],
  ['cityGap95', 'Stadt bewegen, Bilddauer p95', 'ms', [33, 50]],
  ['script', '  darin Skript der Karte je Bild (gebremst)', 'ms'],
  ['gpu', '  CPU des Software-Zeichnens je Bild (ungebremst)', 'ms'],
  ['cityGpu', '  dasselbe, ganze Stadt', 'ms'],
  ['heapMb', 'JS-Speicher, Gebiet offen', 'MB', [150, 100]],
  ['buffersMb', 'dazu Puffer und Wasm (Hauptthread)', 'MB'],
  ['cityHeapMb', 'JS-Speicher, ganze Stadt', 'MB', [150, 100]],
  ['processMb', 'Seitenprozess gesamt (PSS), Gebiet offen', 'MB'],
  ['cityProcessMb', 'Seitenprozess gesamt (PSS), ganze Stadt', 'MB'],
  ['frames', 'Bilder in 5 s Stillstand, Gebiet', '', [0, 0]],
  ['cityFrames', 'Bilder in 5 s Stillstand, Stadt', '', [0, 0]],
];

console.log('SIMULATION without a graphics chip, not a real phone. Is the brake holding?');
for (const { times } of PHONES) {
  const r = await check(times);
  console.log(`  ${times}x: main thread ${r.main.toFixed(1)}x, worker ${r.worker.toFixed(1)}x slower; released ${r.mainAfter.toFixed(1)}x`);
  assert.ok(Math.min(r.main, r.worker) >= times * 0.7 && r.mainAfter < 1.5, `the brake does not hold at ${times}x`);
}
const load = () => loadavg().map((x) => x.toFixed(2)).join(' ');
const loadBefore = load();
console.log(`${cpus().length} cores, load ${loadBefore}; ${SIZE} at ${SCALE} pixels per point, ${RUNS} runs`);

const app = await launch({ size: SIZE, scale: SCALE });
const runs = PHONES.map(() => []);
for (let run = 0; run < RUNS; run++) {
  for (const [i, phone] of PHONES.entries()) {
    const r = await tryOut(app, phone.times);
    runs[i].push({ ...r, real: r.load + r.draw });
    console.log(`  try-out ${phone.name} run ${run + 1}: done`);
  }
}
// the whole city is made once at full speed (that takes minutes when slowed, and is no start of a real Aktion), then moved over slowed
const city = await app.open('Leitung der Aktion', '?debug&stadt');
await city.cdp.send('Emulation.setCPUThrottlingRate', { rate: 1 });
await city.page.waitForTimeout(3000);
for (const [i, phone] of PHONES.entries()) {
  const release = await slow(phone.times);
  for (let run = 0; run < RUNS; run++) {
    const moved = await pan(city.page, 12.5, 0.015);
    const still = await rest(city.page, city.cdp);
    Object.assign(runs[i][run], { cityFps: moved.fps, cityGap95: moved.gap95, cityFrames: still.frames, cityHeapMb: still.heapMb, cityGpu: moved.gpu, cityProcessMb: still.processMb });
    console.log(`  city ${phone.name} run ${run + 1}: done`);
  }
  release();
}
assert.equal(city.errors.length, 0, city.errors.join(' | '));
await app.close();

const round = (x) => (x >= 100 ? x.toFixed(0) : +x.toFixed(1));
const cell = (i, [key, , unit, targets, atLeast]) => {
  const xs = runs[i].map((r) => r[key]);
  const m = median(xs);
  const value = `${round(m)} (${round(Math.min(...xs))}-${round(Math.max(...xs))})`;
  if (!targets) return [value, '-'];
  const met = atLeast ? m >= targets[i] : targets[i] === 0 ? m === 0 : m < targets[i];
  return [value, `${atLeast ? '>=' : targets[i] ? '<' : ''}${targets[i]} ${unit} ${met ? 'erreicht' : 'verfehlt'}`];
};
const table = [['Messwert (Median, min-max)', ...PHONES.flatMap((p) => [`${p.name} ${p.times}x`, 'Ziel'])],
  ...ROWS.map((row) => [`${row[1]}${row[2] ? ` [${row[2]}]` : ''}`, ...PHONES.flatMap((_, i) => cell(i, row))])];
const widths = table[0].map((_, c) => Math.max(...table.map((r) => r[c].length)));
console.log(`\nSIMULATION without a graphics chip, not a real phone. Load ${loadBefore} before, ${load()} after. Taps per run: ${runs[0][0].taps}.`);
console.log(table.map((r) => r.map((v, c) => v.padEnd(widths[c])).join(' | ')).join('\n'));
if (process.env.OUT) writeFileSync(process.env.OUT, JSON.stringify({ size: SIZE, scale: SCALE, load: [loadBefore, load()], phones: PHONES, runs }, null, 1));
