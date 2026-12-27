// The bench (the bar while working on the map) in a browser, on the try-out Aktion: how much of the screen it takes, and that every way of
// using it does what it says. Needs dist-fm (scripts/fm-web-build.sh) and serves it itself.
//   node scripts/fm-e2e/bench-flow.mjs            phone 360 and 390, tablet 820, desktop 1280; light and dark
//   SHOTS=/some/dir node scripts/fm-e2e/bench-flow.mjs   also keeps screenshots
//   KEEP_GOING=1 node scripts/fm-e2e/bench-flow.mjs      names every check that fails instead of stopping at the first (for Gegenproben
//                                                       with several independent faults built in at once); exits 1 if any failed
import { readField } from './field.mjs';
import assert from 'node:assert/strict';
import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';
import { createServer } from 'node:http';
import { mkdtemp, readFile, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { extname, join, normalize } from 'node:path';
import { OTHER_CODE, codePath } from './other-code.mjs';

const { chromium } = createRequire(import.meta.url)('playwright');
const DIST = fileURLToPath(new URL('../../dist-fm/', import.meta.url));
const SHOTS = process.env.SHOTS;
const TYPES = { '.html': 'text/html; charset=utf-8', '.js': 'text/javascript', '.mjs': 'text/javascript', '.css': 'text/css', '.wasm': 'application/wasm', '.svg': 'image/svg+xml', '.png': 'image/png' };
const server = createServer(async (req, res) => {
  const path = normalize(decodeURIComponent(new URL(req.url, 'http://x').pathname)).replace(/^(\.\.[/\\])+/, '');
  const file = join(DIST, path.endsWith('/') ? `${path}index.html` : path);
  let body;
  try { body = await readFile(file); } catch { res.writeHead(404).end(); return; }
  res.writeHead(200, { 'content-type': TYPES[extname(file)] ?? 'application/octet-stream' }).end(body);
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
const base = `http://127.0.0.1:${server.address().port}/`;

let checks = 0;
const failed = [];
const ok = (c, what) => {
  checks++;
  if (!process.env.KEEP_GOING) return assert.ok(c, what);
  if (!c) { failed.push(what); console.log(`NOT OK: ${what}`); }
};
const browser = await chromium.launch();

async function open(width, height, persona, dark = false, { noVibrate = false, slowGround = 0, alone = false, city = false, ask = '' } = {}) {
  const touch = width < 600;
  const context = await browser.newContext({ viewport: { width, height }, hasTouch: touch, isMobile: touch, colorScheme: dark ? 'dark' : 'light' });
  // a browser without vibration (Safari on an iPhone)
  await context.addInitScript(readField);
  if (noVibrate) await context.addInitScript(() => { delete Navigator.prototype.vibrate; });
  // a slow background thread: every answer of the worker that opens Gebiete comes `slowGround` ms late (a slow phone, a big Gebiet)
  if (slowGround) {
    await context.addInitScript((ms) => {
      const desc = Object.getOwnPropertyDescriptor(Worker.prototype, 'onmessage');
      const W = window.Worker;
      window.Worker = function (url, opts) {
        const w = new W(url, opts);
        if (String(url).includes('derive')) {
          Object.defineProperty(w, 'onmessage', { get: () => desc.get.call(w), set: (fn) => desc.set.call(w, (e) => setTimeout(() => fn(e), ms)) });
        }
        return w;
      };
    }, slowGround);
  }
  const page = await context.newPage();
  const errors = [];
  page.on('pageerror', (e) => errors.push(String(e)));
  page.on('console', (m) => { if (/panicked|Content Security Policy/.test(m.text())) errors.push(m.text()); });
  await page.goto(`${base}?debug${alone ? '&allein' : ''}${city ? '&stadt' : ''}${ask && `&${ask}`}`);
  await page.waitForSelector('#splash', { state: 'detached' });
  await page.getByText(persona, { exact: true }).first().click();
  await page.waitForFunction(() => window.__fmMap && document.querySelector('.map canvas'));
  await page.waitForTimeout(900);
  return { context, page, errors };
}

/** Into the Nordstadt (the Gebiet in the middle of the made-up place), from its sheet. */
async function work(page) {
  // the areas are drawn when the map has them, which on a busy machine is later than `open` waits
  await page.waitForFunction(() => window.__fmMap.querySourceFeatures('fm-areas').some((f) => f.properties.key === 'nordstadt'), null, { timeout: 15000 });
  // the middle of the Nordstadt as the map draws it
  const [x, y] = await page.evaluate(() => {
    const m = window.__fmMap; const c = m.getCanvas().getBoundingClientRect();
    const ring = m.querySourceFeatures('fm-areas').find((f) => f.properties.key === 'nordstadt').geometry.coordinates[0];
    const xs = ring.map((p) => m.project(p));
    return [c.x + xs.reduce((a, p) => a + p.x, 0) / xs.length, c.y + xs.reduce((a, p) => a + p.y, 0) / xs.length];
  });
  await page.mouse.click(x, y);
  await page.getByRole('button', { name: /Hier verteilen|Häuser ansehen/ }).first().click();
  await page.waitForSelector('.bench');
  // the houses come from the worker that opens the Gebiet in the background: wait for them, not for a time
  // (as areas below zoom 16, as dots above it)
  await page.waitForFunction(() => ['houses', 'dots'].some((s) => window.__field.all(s).length > 0), null, { timeout: 15000 });
  await page.waitForTimeout(800);
}

/** On the screen, clear of the bars: the open house with the most others close by. A loop around it holds several; for a single one the app
 *  says no number. */
async function crowd(page) {
  return page.evaluate(() => {
    const m = window.__fmMap; const c = m.getCanvas().getBoundingClientRect();
    const open = ['dots', 'houses'].flatMap((s) => window.__field.all(s)).filter((f) => !f.s)
      .map(({ geometry: g }) => m.project(g.type === 'Point' ? g.coordinates : g.coordinates[0][0]))
      .filter((p) => p.x > 85 && p.x < c.width - 85 && p.y > 200 && p.y < c.height - 220).map((p) => [c.x + p.x, c.y + p.y]);
    const near = ([x, y]) => open.filter((p) => Math.hypot(p[0] - x, p[1] - y) < 60).length;
    return open.reduce((best, p) => (near(p) > near(best) ? p : best));
  });
}

/** A spot of the map on the screen that is in no Gebiet and under no control (for a tap on "nothing"). */
/** All the way back to the map: every open place, then the list. */
async function home(page) {
  for (let i = 0; i < 8 && await page.locator(':is(.sheet.open, .page)').count(); i++) {
    await page.keyboard.press('Escape');
    await page.waitForTimeout(250);
  }
}

async function emptySpot(page) {
  return page.evaluate(() => {
    const m = window.__fmMap; const c = m.getCanvas().getBoundingClientRect();
    const boxes = m.querySourceFeatures('fm-areas').map((f) => {
      const xs = f.geometry.coordinates[0].map((p) => m.project(p));
      return [Math.min(...xs.map((p) => p.x)), Math.min(...xs.map((p) => p.y)), Math.max(...xs.map((p) => p.x)), Math.max(...xs.map((p) => p.y))];
    });
    for (let y = c.height * 0.3; y < c.height * 0.75; y += 10) for (let x = 30; x < c.width - 100; x += 10) {
      if (boxes.every(([a, b, cc, d]) => x < a - 20 || x > cc + 20 || y < b - 20 || y > d + 20)) return [c.x + x, c.y + y];
    }
    return null;
  });
}

/** A new Gebiet from the map: the last line of the marker's card (FEATURES.md N5: there is no second button for it). */
async function drawNew(page) {
  await page.getByRole('button', { name: 'Markieren' }).click();
  await page.locator('.marker-card').getByRole('button', { name: 'Neues Gebiet zeichnen' }).click();
  await page.waitForSelector('.bench');
}

const meets = (a, b) => a && b && a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;
/** The menu of a phone: the tiles out of the button at the bottom left. */
async function menu(page) {
  await page.getByRole('button', { name: 'Menü', exact: true }).click();
  await page.locator('.menu-tiles.open').waitFor();
}
/** To a place by its tile. */
async function tile(page, name) {
  await menu(page);
  await page.locator('.tile', { hasText: name }).click();
}
const tiles = (page) => page.locator('.menu-tiles .tile .tile-name').allTextContents();

const rect = (page, sel) => page.evaluate((s) => { const r = document.querySelector(s)?.getBoundingClientRect(); return r && { x: r.x, y: r.y, w: r.width, h: r.height, b: r.bottom }; }, sel);
const paint = (page) => page.locator('.bench-paint').getAttribute('aria-label');
const tool = (page) => page.locator('.bench-tool').getAttribute('aria-label');
const unfolded = (page) => page.evaluate(() => document.querySelector('.bench')?.classList.contains('unfolded'));
const shot = async (page, name) => { if (SHOTS) await page.screenshot({ path: `${SHOTS}/${name}.png` }); };

// 1. a member on phones: the room the bench takes, and every way of using it
for (const [w, h] of [[360, 740], [390, 844]]) {
  const { context, page, errors } = await open(w, h, 'Mitglied');
  if (w === 360) {
    // the menu offers what the rights allow (the server decides; this is the hint): a member does not invite
    await menu(page);
    const places = await tiles(page);
    ok(places.join('|') === 'Läufe|Gebiete|Team|Fortschritt|Hilfe|Einstellungen', `member: the menu offers no inviting (${places.join('|')})`);
    await page.keyboard.press('Escape');
    await page.waitForTimeout(300);
  }
  await work(page);
  const bench = await rect(page, '.bench');
  ok(bench.h <= 56.5, `${w}: the bench is one row (${bench.h} px)`);
  ok(h - bench.y <= 72, `${w}: it takes at most 72 px of the height (${Math.round(h - bench.y)})`);
  ok(bench.w <= w - 24, `${w}: it fits the width with room at the sides (${Math.round(bench.w)} of ${w})`);
  ok(!(await page.locator('.live').isVisible()), `${w}: no live strip while working`);
  // the owner, 2026-11-29: the search stays while marking (a street may need finding)
  ok(await page.getByRole('searchbox', { name: 'Suchen oder Befehl' }).isVisible(), `${w}: the search stays while working`);
  ok(w - (bench.x + bench.w) <= 32, `${w}: the bench sits at the right, under the thumb (${Math.round(w - bench.x - bench.w)} px from the edge)`);
  ok(await page.getByRole('button', { name: 'Norden oben' }).count() === 0, `${w}: no compass while the map points north`);
  ok((await page.locator('.snackbar.open').count()) === 0, `${w}: nothing explains itself on arrival`);
  await shot(page, `bench-${w}-folded`);

  // a tap unfolds the statuses in the same row; a second tap takes one and folds back
  await page.locator('.bench-paint').click();
  await page.waitForTimeout(500);
  ok(await unfolded(page), `${w}: the status unfolds`);
  const row = await rect(page, '.bench');
  ok(row.h <= 56.5 && row.w <= w - 16, `${w}: unfolded it is still one row inside the screen (${Math.round(row.w)} px)`);
  // B5: a lit or pressed status is not cut off: every button sits with room inside the clip of its row
  const room = await page.evaluate(() => {
    const clip = document.querySelector('.fold.open .fold-in').getBoundingClientRect();
    const gaps = [...document.querySelectorAll('.fold.open .fold-in [role="radio"]')].map((b) => b.getBoundingClientRect())
      .flatMap((r) => [r.top - clip.top, clip.bottom - r.bottom, r.left - clip.left, clip.right - r.right]);
    return Math.min(...gaps);
  });
  ok(room >= 3, `${w}: a pressed status is not cut off at the edge of its row (${room.toFixed(1)} px room)`);
  await shot(page, `bench-${w}-status`);
  await page.getByRole('radio', { name: 'Später' }).click();
  await page.waitForTimeout(500);
  ok(!(await unfolded(page)) && (await paint(page)) === 'Status: Später', `${w}: a tap takes "Später" and folds`);

  // press, slide, let go: one gesture takes a status
  const trigger = await rect(page, '.bench-paint');
  await page.mouse.move(trigger.x + trigger.w / 2, trigger.y + trigger.h / 2);
  await page.mouse.down();
  await page.waitForTimeout(450);
  const target = await rect(page, '[data-pick="p3"]');
  await page.mouse.move(target.x + target.w / 2, target.y + target.h / 2, { steps: 6 });
  ok(await page.locator('[data-pick="p3"].hover').count() === 1, `${w}: the choice under the finger lifts`);
  await page.mouse.up();
  await page.waitForTimeout(400);
  ok(!(await unfolded(page)) && (await paint(page)) === 'Status: Geht nicht', `${w}: slide and let go takes "Geht nicht"`);

  // let go away from every choice: nothing changes
  const t2 = await rect(page, '.bench-paint');
  await page.mouse.move(t2.x + t2.w / 2, t2.y + t2.h / 2);
  await page.mouse.down();
  await page.mouse.move(t2.x + t2.w / 2, t2.y - 150, { steps: 5 });
  await page.mouse.up();
  await page.waitForTimeout(400);
  ok(!(await unfolded(page)) && (await paint(page)) === 'Status: Geht nicht', `${w}: letting go elsewhere takes nothing`);

  // the tools the same way; a tap on the map folds the row and marks nothing
  await page.locator('.bench-tool').click();
  await page.waitForTimeout(500);
  await shot(page, `bench-${w}-tools`);
  // the status of every house and street the map holds here, read from the map's state (not from what happens to be drawn this frame)
  const ids = await page.evaluate(() => ['houses', 'streets'].flatMap((source) => window.__field.all(source).map((f) => [source, f.key])));
  const states = (list) => page.evaluate((list) => JSON.stringify(list.map(([source, id]) => [id, window.__field.state(source, id).s ?? null])), list);
  const before = await states(ids);
  const map = await rect(page, '.map');
  await page.mouse.click(map.x + map.w * 0.4, map.y + map.h * 0.45);
  await page.waitForTimeout(400);
  ok(!(await unfolded(page)), `${w}: a tap on the map folds the row`);
  const after = await states(ids);
  ok(ids.length > 20 && before === after, `${w}: and marks nothing (${ids.length} looked at)`);

  // Lasso: a loop around houses sets them all, the bench steps away while the finger draws, and the count rises over it
  await page.locator('.bench-tool').click();
  await page.waitForTimeout(400);
  await page.getByRole('radio', { name: 'Lasso' }).click();
  await page.waitForTimeout(400);
  ok((await tool(page)) === 'Werkzeug: Lasso', `${w}: Lasso in the hand`);
  const [cx, cy] = await crowd(page);
  const loop = Array.from({ length: 24 }, (_, i) => [cx + 70 * Math.cos((i / 23) * 2 * Math.PI), cy + 70 * Math.sin((i / 23) * 2 * Math.PI)]);
  await page.mouse.move(loop[0][0], loop[0][1]);
  await page.mouse.down();
  await page.waitForTimeout(260);
  for (const [x, y] of loop.slice(1, 12)) await page.mouse.move(x, y);
  await page.waitForTimeout(250);
  ok(await page.locator('.bench.away').count() === 1, `${w}: the bench steps away while a finger draws`);
  // the loop is filled, as in v5, on a canvas of its own over the map (a map fill tears a loop that crosses itself, FEATURES.md B2): inside
  // the loop the canvas is tinted, the map's ink layer holds nothing
  const ink = await page.evaluate(([x, y]) => {
    const el = document.querySelector('.map canvas.fm-ink'); if (!el) return null;
    const r = el.getBoundingClientRect(); const k = el.width / r.width;
    const a = (px, py) => el.getContext('2d').getImageData(Math.round((px - r.x) * k), Math.round((py - r.y) * k), 1, 1).data[3];
    return { inside: a(x, y), outside: a(x + 150, y + 150), layer: window.__fmMap.getSource('fm-ink').serialize().data.features.length };
  }, [cx, cy + 35]);
  ok(ink && ink.inside > 20 && ink.inside < 120 && ink.outside === 0 && ink.layer === 0, `${w}: the lasso is a see-through filled shape on its own canvas (${JSON.stringify(ink)})`);
  for (const [x, y] of loop.slice(12)) await page.mouse.move(x, y);
  await page.mouse.up();
  await page.waitForTimeout(150);
  const flash = await page.locator('.bench-flash').textContent().catch(() => null);
  ok(flash && Number(flash.trim()) > 1, `${w}: the count rises over the bench (${flash?.trim()})`);
  await shot(page, `bench-${w}-flash`);
  await page.waitForTimeout(600);
  ok(await page.locator('.bench.away').count() === 0, `${w}: and comes back`);
  ok(await page.getByRole('button', { name: 'Zurück' }).isEnabled(), `${w}: a step back is offered`);
  await page.getByRole('button', { name: 'Zurück' }).click();
  await page.waitForTimeout(300);
  ok((await page.locator('.bench-flash').textContent()).includes('Zurück'), `${w}: the step back is said over the bench`);

  // done: the bench goes, the bar of the map comes back
  await page.getByRole('button', { name: 'Fertig' }).click();
  await page.waitForTimeout(400);
  ok(await page.locator('.bench').count() === 0 && await page.locator('.workbar.idle').count() === 1, `${w}: done leaves the Gebiet`);
  ok(errors.length === 0, `${w}: no errors: ${errors.join(' | ')}`);
  await context.close();
}

// 2. keys on a desktop: 1 2 3 and T W S L A, Escape folds
{
  const { context, page, errors } = await open(1280, 800, 'Mitglied', true);
  // the list beside the map says how many houses each Gebiet has (counted when its map was pinned, nothing to put together for it)
  ok(await page.locator('.panel .list-item', { hasText: 'Nordstadt' }).first().textContent().then((t) => /[1-9]\d* Häuser/.test(t)), 'desktop: the list shows the houses of a Gebiet');
  await work(page);
  // and it follows the marks as they come (B15: a row keyed by the Gebiet's name alone kept its old numbers): a loop of the lasso
  const was = await page.locator('.panel .list-item', { hasText: 'Nordstadt' }).first().textContent();
  await page.keyboard.press('l');
  const spots = await page.evaluate(() => {
    const m = window.__fmMap; const c = m.getCanvas().getBoundingClientRect();
    return m.queryRenderedFeatures({ layers: m.getStyle().layers.filter((l) => ['houses', 'dots'].includes(l['source-layer'])).map((l) => l.id) })
      .map((f) => m.project(f.geometry.type === 'Point' ? f.geometry.coordinates : f.geometry.coordinates[0][0])).map((p) => [p.x + c.x, p.y + c.y]);
  });
  const [lx, ly] = spots[Math.floor(spots.length / 2)];
  const ring = Array.from({ length: 24 }, (_, i) => [lx + 90 * Math.cos((i / 23) * 2 * Math.PI), ly + 90 * Math.sin((i / 23) * 2 * Math.PI)]);
  await page.mouse.move(ring[0][0], ring[0][1]);
  await page.mouse.down();
  await page.waitForTimeout(260);
  for (const [x, y] of ring.slice(1)) await page.mouse.move(x, y);
  await page.mouse.up();
  const followed = await page.waitForFunction((w) => [...document.querySelectorAll('.panel .list-item')].some((r) => r.textContent.includes('Nordstadt') && r.textContent !== w), was, { timeout: 8000 }).then(() => true, () => false);
  ok(followed, `desktop: the list follows the marks (${was.trim()} -> ${(await page.locator('.panel .list-item', { hasText: 'Nordstadt' }).first().textContent()).trim()})`);
  await page.keyboard.press('2');
  ok((await paint(page)) === 'Status: Später', 'desktop: 2 is "Später"');
  await page.keyboard.press('w');
  ok((await tool(page)) === 'Werkzeug: Wischen', 'desktop: W is Wischen');
  await page.locator('.bench-tool').click();
  await page.waitForTimeout(400);
  await shot(page, 'bench-1280-dark-tools');
  await page.keyboard.press('Escape');
  await page.waitForTimeout(300);
  ok(!(await unfolded(page)), 'desktop: Escape folds');
  const bench = await rect(page, '.bench');
  ok(bench.h <= 56.5, 'desktop: the same one row');
  await shot(page, 'bench-1280-dark');
  ok(errors.length === 0, `desktop: no errors: ${errors.join(' | ')}`);
  await context.close();
}

// 2b. a tablet is used like a phone (owner, 2026-11-29): no rail, no tab bar: the tiles are the way; the bench at the right edge
{
  const { context, page, errors } = await open(820, 1180, 'Gruppenleitung');
  ok(await page.locator('.rail-nav, .bar-nav').count() === 0, 'tablet: no rail, no tab bar');
  await menu(page);
  await page.waitForTimeout(500);
  const grid = await rect(page, '.menu-tiles');
  ok(grid.x <= 24 && grid.w <= 430, `tablet: the tiles stay at their button, as wide as on a phone (${Math.round(grid.w)} px)`);
  await page.keyboard.press('Escape');
  await work(page);
  const bench = await rect(page, '.bench');
  ok(bench.h <= 56.5 && 820 - (bench.x + bench.w) <= 32, 'tablet: one row, at the right edge, under the thumb');
  ok(await page.locator('.workbar.idle').count() === 0, 'tablet: while working only the bench at the bottom');
  await shot(page, 'bench-820');
  ok(errors.length === 0, `tablet: no errors: ${errors.join(' | ')}`);
  await context.close();
}

// 10. the way around on a phone (FEATURES.md N1-N4): one button at the bottom left, out of which the tiles grow; a tile opens its place as a
//     page. The search bar has the commands under it, and at rest says how far it is. Nothing floats over a page
{
  const { context, page, errors } = await open(390, 844, 'Leitung der Aktion');
  const search = page.getByRole('searchbox', { name: 'Suchen oder Befehl' });
  ok(await page.locator('.bar-nav').count() === 0, 'way: no tab bar');
  const [bar, rail, left, right] = [await rect(page, '.top .searchbar'), await rect(page, '.rail'), await rect(page, '.menu-btn'), await rect(page, '.workbar .acts')];
  ok(rail.y - bar.b <= 24, `way: the map buttons right under the search (${Math.round(rail.y - bar.b)} px)`);
  ok(left.x <= 24 && 390 - (right.x + right.w) <= 24 && left.x + left.w < right.x && left.b === right.b && 844 - left.b <= 24,
    `way: the menu at the bottom left, the actions at the bottom right (${JSON.stringify([left, right])})`);
  const acts = await page.locator('.workbar .acts button').evaluateAll((bs) => bs.map((b) => b.getAttribute('aria-label')));
  ok(acts.join('|') === 'Mein Standort|Lauf starten|Markieren', `way: what can be done on the map (${acts.join('|')})`);
  // the tiles: every place once, each with the number that matters; the first is two wide, no gap, all of it on the screen without scrolling
  await menu(page);
  await page.waitForTimeout(500);
  const places = await tiles(page);
  ok(places.join('|') === 'Läufe|Gebiete|Team|Fortschritt|Einladen|Aktion|Hilfe|Einstellungen', `way: the places (${places.join('|')})`);
  const values = await page.locator('.tile').evaluateAll((all) => all.map((x) => x.querySelector('.tile-value')?.textContent ?? ''));
  ok(values[0] === '1 läuft' && /^\d+ %$/.test(values[1]) && Number(values[2]) >= 8 && values.slice(3).every((v) => v === ''), `way: what the tiles say (${values.join('|')})`);
  ok(await page.locator('.menu-rest').textContent() === 'Noch 5 Tage', 'way: how long the Aktion still goes');
  const grid = await page.evaluate(() => {
    const box = document.querySelector('.menu-tiles'), all = [...document.querySelectorAll('.tile')].map((t) => t.getBoundingClientRect()), inner = document.querySelector('.tiles').getBoundingClientRect();
    const rows = Object.values(Object.groupBy(all, (r) => Math.round(r.top)));
    return { full: rows.every((r) => Math.abs(Math.min(...r.map((x) => x.left)) - inner.left) < 1 && Math.abs(Math.max(...r.map((x) => x.right)) - inner.right) < 1),
      first: rows[1].length === 3 && Math.abs(all[0].right - rows[1][1].right) < 1, fits: box.scrollHeight <= box.clientHeight + 1, top: box.getBoundingClientRect().top, bottom: box.getBoundingClientRect().bottom };
  });
  ok(grid.full && grid.first && grid.fits, `way: the tiles fill their rows, the first as wide as two of three, nothing to scroll (${JSON.stringify(grid)})`);
  ok(grid.top > bar.b + 200 && grid.bottom < left.y, `way: the tiles stand over their button and leave the map in view (${Math.round(grid.top)} px)`);
  ok(await page.locator('.workbar .acts').count() === 0, 'way: the open menu has the bottom of the map to itself');
  await shot(page, 'way-menu');
  const shut = async () => { await page.waitForTimeout(300); return await page.locator('.menu-tiles.open').count() === 0 && !(await page.locator(':is(.sheet.open, .page)').count()); };
  // three ways to fold it, and none does anything else
  await page.mouse.click(150, 260);
  ok(await shut(), 'way: a tap on the map only folds the menu');
  await menu(page);
  await page.keyboard.press('Escape');
  ok(await shut(), 'way: Escape folds it');
  await menu(page);
  await page.getByRole('button', { name: 'Schließen', exact: true }).first().click();
  ok(await shut(), 'way: so does its button');
  // the empty bar: the commands under it, and the menu folds for it
  await menu(page);
  await search.click();
  ok(await page.locator('.menu-tiles.open').count() === 0 && (await page.locator('.hits .list-headline').allTextContents()).includes('Neues Gebiet zeichnen'), 'way: the empty search has the commands');
  // typing makes it the search; Escape folds it
  await page.keyboard.type('hilfe');
  await page.waitForTimeout(300);
  ok((await page.locator('.hits .list-item').allTextContents()).some((t) => t.includes('Hilfe')), 'way: typing searches');
  await page.keyboard.press('Escape');
  await page.waitForTimeout(300);
  ok(await page.locator('.search-page').count() === 0, 'way: Escape folds it');
  // a place opens as a page; its head is the bar where the bar was: back, and a field that filters the list
  await tile(page, 'Gebiete');
  await page.waitForSelector('.page');
  ok(await page.locator('.page-title').textContent() === 'Gebiete' && await page.locator('.menu-tiles.open').count() === 0, 'way: Gebiete opens as a page, the menu folds');
  // the way back at the bottom start, what can be done at the bottom end: beside each other, nowhere else a button floats
  await page.waitForTimeout(500);
  const [back, ends] = [await rect(page, '.page-back'), await rect(page, '.page .acts')];
  ok(back.x <= 24 && 390 - (ends.x + ends.w) <= 24 && back.x + back.w < ends.x && [back, ends].every((r) => 844 - r.b <= 24 && r.h >= 48),
    `way: back at the bottom left, the actions at the bottom right (${JSON.stringify([back, ends])})`);
  ok(JSON.stringify(back) === JSON.stringify(left), 'way: the way back stands where the menu stands on the map');
  ok(await page.locator('.page .acts button').count() <= 3 && await page.locator('.page .acts button.main').count() === 1, 'way: at most three actions, one of them the main one');
  await page.waitForTimeout(600);
  const filter = page.getByRole('searchbox', { name: 'Gebiete durchsuchen' });
  const all = await page.locator('.page .list-item .list-headline').allTextContents();
  await filter.fill('nord');
  await page.waitForTimeout(300);
  const some = await page.locator('.page .list-item .list-headline').allTextContents();
  ok(some.length > 0 && some.length < all.length && !some.includes('Südviertel'), `way: the field filters the list (${some.join(', ')} of ${all.length})`);
  await filter.fill('xyzzy');
  await page.waitForTimeout(300);
  ok(await page.locator('.page .list-item').count() === 0 && await page.locator('.page .search-none').isVisible(), 'way: nothing fits, and it says so');
  await filter.fill('');
  await page.waitForTimeout(300);
  await shot(page, 'way-page');
  // from the list into a Gebiet and on to its notes: every step back leads to the place before, and the list stands where it was left
  const over = page.locator('.shell ~ .page .page-title');
  await page.evaluate(() => { document.querySelector('.page-scroll').scrollTop = 60; });
  await page.locator('.page .list-item', { hasText: 'Nordstadt' }).click();
  ok(await over.textContent() === 'Nordstadt', 'way: a Gebiet opens as a page over the list');
  await page.getByRole('button', { name: 'Hinweise' }).click();
  ok(await over.textContent() === 'Hinweise', 'way: and its notes over it');
  await page.locator('.shell ~ .page .page-back').click();
  ok(await over.textContent() === 'Nordstadt', 'way: one step back is the Gebiet');
  await page.keyboard.press('Escape');
  await page.waitForTimeout(300);
  ok(await over.count() === 0 && await page.evaluate(() => document.querySelector('.page-scroll').scrollTop) === 60, 'way: Escape does the same: the list, scrolled where it was');
  // a new Gruppe shows at once, also before it has a Gebiet (FEATURES.md B8)
  await page.getByRole('button', { name: 'Neue Gruppe' }).click();
  await page.getByLabel('Name').fill('Westend');
  await page.getByRole('button', { name: 'Anlegen' }).click();
  await page.waitForTimeout(500);
  const heads = await page.locator('.page .studio-group .list-heading').allTextContents();
  ok(heads.some((h) => h.includes('Gruppe Westend')), `way: a new Gruppe shows at once, before it has a Gebiet (${heads.join(', ')})`);
  // the first Escape empties the field, the next one goes back to the map
  await filter.fill('nord');
  await page.keyboard.press('Escape');
  await page.waitForTimeout(200);
  ok(await filter.inputValue() === '' && await page.locator('.page').count() === 1, 'way: Escape empties the field first');
  await page.keyboard.press('Escape');
  await page.waitForTimeout(300);
  ok(await page.locator('.page').count() === 0, 'way: then back to the map');
  // Team holds people and inviting; its field finds a person
  await tile(page, 'Team');
  await page.waitForSelector('.page');
  ok(await page.locator('.page-title').textContent() === 'Team', 'way: Team opens as a page');
  await page.waitForTimeout(300);
  await page.getByRole('searchbox', { name: 'Team durchsuchen' }).fill('anna');
  await page.waitForTimeout(300);
  const people = await page.locator('.page .list-item .list-headline').allTextContents();
  ok(people.length === 1 && people[0].startsWith('Anna'), `way: the field finds a person (${people.join(', ')})`);
  await page.getByRole('searchbox', { name: 'Team durchsuchen' }).fill('');
  await page.waitForTimeout(300);
  // nothing floats over a page: scrolled to the end, a finger anywhere on the last entry meets the entry, also at its end and its lower
  // edge (where the button at the bottom of the map stands; this page has more entries than fit, and the map shows that button here)
  ok(await page.locator('.workbar .acts').count() === 1, 'way: the map has its buttons at the bottom while the page is open');
  await page.evaluate(() => { const b = document.querySelector('.page .page-scroll'); b.scrollTop = b.scrollHeight; });
  await page.waitForTimeout(200);
  ok(await page.evaluate(() => {
    const r = [...document.querySelectorAll('.page .list-item')].pop().getBoundingClientRect();
    const xs = [r.x + r.width / 2, r.right - 24], ys = [r.y + 8, r.y + r.height / 2, r.bottom - 8];
    return r.bottom > innerHeight - 140 && xs.every((x) => ys.every((y) => document.elementFromPoint(x, y)?.closest('.page .list-item') != null));
  }), 'way: nothing covers the last entry of a page');
  await page.getByRole('button', { name: 'Zurück' }).click();
  await page.waitForTimeout(300);
  ok(await page.locator('.page').count() === 0, 'way: back to the map');
  // the map buttons: zoom on a phone too
  ok(await page.getByRole('button', { name: 'Näher' }).isVisible() && await page.getByRole('button', { name: 'Weiter weg' }).isVisible(), 'map buttons: zoom on a phone');
  // a message stands above the buttons at the bottom, not on them
  await page.evaluate(() => { const s = document.querySelector('.snackbar'); s.classList.add('open'); s.querySelector('.grow').textContent = 'Eine Meldung'; });
  await page.waitForTimeout(500);
  const snack = await rect(page, '.snackbar');
  ok(!meets(snack, await rect(page, '.workbar.idle')), `way: a message does not cover the buttons at the bottom (${Math.round(snack.b)} px)`);
  await page.evaluate(() => document.querySelector('.snackbar').classList.remove('open'));
  // and so does a note (what went well, FEATURES.md U9): small, light, above the buttons
  await page.evaluate(() => { const n = document.querySelector('.note'); n.classList.add('open'); n.textContent = 'Einladung erstellt'; });
  await page.waitForTimeout(500);
  const note = await rect(page, '.note');
  ok(note.w < 300 && !meets(note, await rect(page, '.workbar.idle')), `way: a note is small and does not cover the buttons at the bottom (${Math.round(note.w)} px wide, ${Math.round(note.b)} px)`);
  // a long one is as wide as the screen allows, and still stands above the buttons
  await page.evaluate(() => { document.querySelector('.note').textContent = 'Passkey angelegt. Ab jetzt geht die Anmeldung ohne Passwort.'; });
  await page.waitForTimeout(300);
  const long = await rect(page, '.note');
  ok(!meets(long, await rect(page, '.workbar.idle')), `way: a long note does not cover them either (${Math.round(long.w)} px wide, ${Math.round(long.b)} px)`);
  await page.evaluate(() => document.querySelector('.note').classList.remove('open'));
  ok(errors.length === 0, `way: no errors: ${errors.join(' | ')}`);
  await context.close();
}

// 11. the marker (FEATURES.md N5): the main one of the buttons at the bottom right. It asks which Gebiet and how (with the Lauf under way, a new Lauf, without one),
//     then the bench takes its place, and "Fertig" brings it back. Being out with a Lauf is what the others see ("gerade online" in it).
{
  const { context, page, errors } = await open(390, 844, 'Mitglied');
  const marker = page.getByRole('button', { name: 'Markieren' });
  const search = page.getByRole('searchbox', { name: 'Suchen oder Befehl' });
  // how many are out with the Lauf of the Nordstadt, as its sheet says (the others' devices hear the same)
  const online = async () => {
    await search.fill('Nordstadt');
    await page.locator('.hits .best button').click();
    await page.locator(':is(.sheet.open, .shell ~ .page) .gebiet-sheet').waitFor();
    const n = Number((await page.locator(':is(.sheet.open, .shell ~ .page)').textContent()).match(/(\d+) gerade online/)?.[1]);
    await page.keyboard.press('Escape');
    await page.waitForTimeout(300);
    return n;
  };
  const becomes = async (want) => { let n; for (let i = 0; i < 12; i++) { n = await online(); if (n === want) break; await page.waitForTimeout(500); } return n; };
  // the server says who is out on its next beat, not with the first picture: nobody at all means the device has not heard of it yet
  let before = 0;
  for (let i = 0; i < 20 && !before; i++) { before = await online(); if (!before) await page.waitForTimeout(250); }
  ok(before > 0, `marker: the others are out with the Lauf (${before})`);
  ok(await marker.isVisible() && await page.getByRole('button', { name: 'Gebiet zeichnen' }).count() === 0, 'marker: a button at the bottom, no pen');
  const btn = await rect(page, '.workbar .act.main');
  ok(390 - (btn.x + btn.w) <= 24 && 844 - btn.b <= 24 && btn.w >= 56, `marker: at the bottom right, under the thumb (${Math.round(btn.w)} px wide, ${Math.round(390 - btn.x - btn.w)} px from the right, ${Math.round(844 - btn.b)} px from the bottom)`);
  await marker.click();
  await page.waitForTimeout(500);
  const rows = await page.locator('.marker-card .list-item .list-headline').allTextContents();
  ok(rows[0] === 'Nordstadt' && rows.includes('Am Hang') && !rows.includes('Südviertel') && !rows.includes('Neues Gebiet zeichnen'), `marker: the member's Gebiete, the one with a Lauf first (${rows.join(', ')})`);
  const card = await rect(page, '.marker-card');
  ok(card.b <= btn.y - 4 && card.x >= 0 && card.y > (await rect(page, '.top .searchbar')).b, 'marker: the card stands above the button, on the screen, under the search');
  await shot(page, 'marker-card');
  // a tap on the map closes it and does nothing else; so does Escape
  await page.mouse.click(100, 300);
  await page.waitForTimeout(400);
  ok(!(await page.locator('.marker.open').count()) && !(await page.locator(':is(.sheet.open, .shell ~ .page)').count()), 'marker: a tap on the map only closes the card');
  await marker.click();
  await page.waitForTimeout(300);
  await page.keyboard.press('Escape');
  await page.waitForTimeout(300);
  ok(!(await page.locator('.marker.open').count()), 'marker: Escape closes the card');
  // the Nordstadt has a Lauf under way: with it, or without
  await marker.click();
  await page.locator('.marker-card').getByRole('button', { name: /^Nordstadt/ }).click();
  await page.waitForTimeout(300);
  const how = await page.locator('.marker-card .list-item .list-headline').allTextContents();
  ok(how.join('|') === 'Mitmachen|Ohne Lauf', `marker: with the Lauf under way or without (${how.join('|')})`);
  await shot(page, 'marker-how');
  await page.locator('.marker-card').getByRole('button', { name: /^Mitmachen/ }).click();
  await page.waitForSelector('.bench');
  ok(await page.locator('.workbar.idle').count() === 0 && await page.locator('.bench').isVisible(), 'marker: the bench takes the place of the buttons');
  const now = await becomes(before + 1);
  ok(now === before + 1, `marker: out with the Lauf, one more is online in it (${before} -> ${now})`);
  await page.getByRole('button', { name: 'Fertig' }).click();
  await page.waitForTimeout(400);
  ok(await page.locator('.bench').count() === 0 && await marker.isVisible(), 'marker: "Fertig" brings the button back');
  const after = await becomes(before);
  ok(after === before, `marker: done, no longer out with the Lauf (${after})`);
  ok(errors.length === 0, `marker: no errors: ${errors.join(' | ')}`);
  await context.close();
}
// 11b. the Leitung: a new Gebiet is the last line of the card; a Gebiet without a Lauf offers to start one, and starting it goes marking
{
  const { context, page, errors } = await open(390, 844, 'Leitung der Aktion');
  await page.getByRole('button', { name: 'Markieren' }).click();
  await page.waitForTimeout(400);
  const rows = await page.locator('.marker-card .list-item .list-headline').allTextContents();
  ok(rows[rows.length - 1] === 'Neues Gebiet zeichnen', `marker: who may draw finds a new Gebiet as the last line (${rows.join(', ')})`);
  await page.locator('.marker-card').getByRole('button', { name: /^Am Hang/ }).click();
  await page.waitForTimeout(300);
  const how = await page.locator('.marker-card .list-item .list-headline').allTextContents();
  ok(how.join('|') === 'Lauf starten|Ohne Lauf', `marker: no Lauf under way: start one, or without (${how.join('|')})`);
  await page.locator('.marker-card').getByRole('button', { name: /^Lauf starten/ }).click();
  await page.locator(':is(.sheet.open, .shell ~ .page)').getByRole('button', { name: 'Lauf starten' }).click();
  const working = await page.waitForSelector('.bench', { timeout: 5000 }).then(() => true, () => false);
  ok(working && !(await page.locator(':is(.sheet.open, .shell ~ .page)').count()), 'marker: the Lauf is started and the bench is there');
  // who starts a Lauf is out with it: its page offers no "Mitmachen"
  await page.locator('.bench-ring').click();
  await page.locator(':is(.sheet.open, .shell ~ .page)').getByRole('button', { name: 'Lauf ansehen' }).click();
  await page.locator('.lauf-sheet').waitFor();
  ok(await page.locator('.lauf-sheet').getByRole('button', { name: 'Mitmachen' }).count() === 0, 'marker: the starter is in it already');
  await page.keyboard.press('Escape');
  await page.keyboard.press('Escape');
  await page.waitForTimeout(400);
  await page.waitForFunction(() => ['houses', 'dots'].some((s) => window.__field.all(s).length > 0), null, { timeout: 15000 });
  await page.waitForTimeout(800);
  await page.evaluate(() => {
    const m = window.__fmMap; const ring = m.querySourceFeatures('fm-areas').find((f) => f.properties.key === 'am-hang').geometry.coordinates[0];
    m.jumpTo({ center: [0, 1].map((i) => ring.reduce((a, p) => a + p[i], 0) / ring.length), zoom: 17.5 });
  });
  await page.waitForTimeout(600);
  // an open house, looked up right before the tap: others of the try-out mark too, and a tap on a done house opens it again
  const house = await page.evaluate(() => {
    const m = window.__fmMap; const canvas = m.getCanvas(); const c = canvas.getBoundingClientRect();
    for (const f of window.__field.all('houses')) {
      if (f.s) continue;
      const p = m.project(f.geometry.coordinates[0].slice(0, 4).reduce((a, q) => [a[0] + q[0] / 4, a[1] + q[1] / 4], [0, 0]));
      if (document.elementFromPoint(c.x + p.x, c.y + p.y) === canvas) return [c.x + p.x, c.y + p.y];
    }
    return null;
  });
  ok(house, 'marker: an open house on the screen');
  await page.mouse.click(house[0], house[1]);
  // done marking, the Lauf goes on: its clock stands where the flag stood, counts, and leads to its page
  await page.getByRole('button', { name: 'Fertig' }).click();
  const clock = page.getByRole('button', { name: 'Mein Lauf' });
  await clock.waitFor();
  // every second shows, one after the other: none is skipped, none stands twice as long
  const shown = await clock.evaluate((el) => new Promise((done) => {
    const seen = [el.textContent.trim()];
    const look = new MutationObserver(() => { const now = el.textContent.trim(); if (now !== seen[seen.length - 1]) seen.push(now); });
    look.observe(el, { childList: true, characterData: true, subtree: true });
    setTimeout(() => { look.disconnect(); done(seen); }, 5000);
  }));
  const seconds = shown.map((x) => x.split(':').reduce((n, p) => n * 60 + Number(p), 0));
  ok(shown.every((x) => /^\d+:\d\d$/.test(x)) && seconds.length >= 5 && seconds.every((s, i) => i === 0 || s === seconds[i - 1] + 1), `marker: the clock of the own Lauf counts every second (${shown.join(', ')})`);
  ok(await page.getByRole('button', { name: 'Lauf starten' }).count() === 0, 'marker: and no second one is offered beside it');
  await shot(page, 'marker-clock');
  // in a Lauf there is nothing left to ask: one tap goes on marking in it
  await page.getByRole('button', { name: 'Markieren' }).click();
  await page.locator('.bench').waitFor();
  ok(!(await page.locator('.marker.open').count()), 'marker: in the own Lauf one tap goes on marking');
  await page.getByRole('button', { name: 'Fertig' }).click();
  await clock.waitFor();
  await clock.click();
  const counted = await page.waitForFunction(() => document.querySelector('.lauf-sheet .stat-n')?.textContent === '1', null, { timeout: 8000 }).then(() => true, () => false);
  ok(counted, `marker: what the starter marks counts for the Lauf (${await page.locator('.lauf-sheet .stat-n').first().textContent()})`);
  ok(await page.locator('.acts').getByRole('button', { name: 'Mitmachen' }).count() === 0, 'marker: the starter is in it already');
  ok(errors.length === 0, `marker: no errors: ${errors.join(' | ')}`);
  await context.close();
}

// 12. the map's buttons and the map on request (FEATURES.md N6, N7): closer, farther, all Gebiete; the compass only while the
//     map is turned.
//     A tap on an empty spot puts everything floating away and the next one brings it back; a finger dragging the map lets the buttons step
//     back until it lets go.
{
  const { context, page, errors } = await open(390, 844, 'Mitglied');
  const names = await page.locator('.rail button').evaluateAll((bs) => bs.map((b) => b.getAttribute('aria-label')));
  ok(names.join('|') === 'Näher|Weiter weg|Alle Gebiete zeigen|Häuser aller Gebiete zeigen', `buttons: closer, farther, all Gebiete, the houses of all (${names.join('|')})`);
  // all Gebiete: the map goes far enough out to hold every one of them (owner, 2026-11-29: the focus over all is wanted on the map)
  await page.evaluate(() => window.__fmMap.jumpTo({ zoom: 18 }));
  await page.waitForTimeout(300);
  await page.getByRole('button', { name: 'Alle Gebiete zeigen' }).click();
  await page.waitForTimeout(900);
  const all = await page.evaluate(() => {
    const m = window.__fmMap; const b = m.getBounds();
    return m.querySourceFeatures('fm-areas').every((f) => f.geometry.coordinates[0].every(([x, y]) => b.contains([x, y])));
  });
  ok(all, 'buttons: "Alle Gebiete zeigen" brings every Gebiet into view');
  await page.evaluate(() => window.__fmMap.setBearing(40));
  await page.waitForTimeout(500);
  const compass = page.getByRole('button', { name: 'Norden oben' });
  ok(await compass.isVisible(), 'buttons: the compass comes when the map is turned');
  await compass.click();
  await page.waitForTimeout(1000);
  ok(await compass.count() === 0 && Math.abs(await page.evaluate(() => window.__fmMap.getBearing())) < 0.5, 'buttons: north again, and the compass goes');
  const shown = async () => Promise.all(['.top .searchbar', '.rail', '.menu-btn', '.workbar .acts'].map((sel) => page.locator(sel).isVisible()));
  const spot = await emptySpot(page);
  ok(spot, 'bare: an empty spot on the screen');
  await page.mouse.click(spot[0], spot[1]);
  await page.waitForTimeout(500);
  ok((await shown()).every((v) => !v) && await page.locator(':is(.sheet.open, .shell ~ .page)').count() === 0, `bare: a tap on an empty spot gives the screen to the map, and opens nothing (${await shown()})`);
  await shot(page, 'bare');
  await page.mouse.click(spot[0], spot[1]);
  await page.waitForTimeout(500);
  ok((await shown()).every((v) => v), `bare: the next tap brings it all back (${await shown()})`);
  await page.mouse.click(spot[0], spot[1]);
  await page.waitForTimeout(500);
  await page.keyboard.press('Escape');
  await page.waitForTimeout(500);
  ok((await shown()).every((v) => v), 'bare: so does Escape');
  // put away, a tap on a Gebiet opens it, and everything is back
  await page.mouse.click(spot[0], spot[1]);
  await page.waitForTimeout(500);
  const [nx, ny] = await page.evaluate(() => {
    const m = window.__fmMap; const c = m.getCanvas().getBoundingClientRect();
    const ring = m.querySourceFeatures('fm-areas').find((f) => f.properties.key === 'nordstadt').geometry.coordinates[0];
    const xs = ring.map((p) => m.project(p));
    return [c.x + xs.reduce((a, p) => a + p.x, 0) / xs.length, c.y + xs.reduce((a, p) => a + p.y, 0) / xs.length];
  });
  await page.mouse.click(nx, ny);
  await page.waitForSelector(':is(.sheet.open, .shell ~ .page)');
  ok(await page.locator('.top .searchbar').isVisible(), 'bare: a tap on a Gebiet opens it and brings the rest back');
  await page.keyboard.press('Escape');
  await page.waitForTimeout(400);
  // a drag: the buttons step back while the finger moves, and come back when it lets go
  const opacity = () => page.evaluate(() => ['.rail', '.workbar.idle'].map((sel) => Number(getComputedStyle(document.querySelector(sel)).opacity)));
  await page.mouse.move(spot[0], spot[1]);
  await page.mouse.down();
  await page.mouse.move(spot[0] + 60, spot[1] + 40, { steps: 8 });
  await page.waitForTimeout(400);
  const during = await opacity();
  await page.mouse.up();
  await page.waitForTimeout(500);
  const after = await opacity();
  ok(during.every((o) => o < 0.2), `drag: the buttons step back while the map moves (${during})`);
  ok(after.every((o) => o > 0.9), `drag: and come back when the finger lets go (${after})`);
  ok(errors.length === 0, `map: no errors: ${errors.join(' | ')}`);
  await context.close();
}

// 13. fingers on a phone (found on the owner's phone, 2026-11-29): touch events, not a mouse. The browser ends the pointer of a touch after
//     its first move, so the tools must follow the touch itself. As in v5: a finger that rests a moment is taken by the tool (a ring shows
//     it) and draws, the map stays; Lasso and Wischen set houses, Wischen is a wide see-through stroke (FEATURES.md B4); a finger that moves
//     at once moves the map, and so do two fingers.
//     In a browser without vibration, as on an iPhone or iPad: there the buzz of the ring once threw, and nothing was drawn (iPad, 2026-12-24).
{
  const { context, page, errors } = await open(390, 844, 'Mitglied', false, { noVibrate: true });
  await page.getByRole('button', { name: 'Markieren' }).tap();
  await page.locator('.marker-card').getByRole('button', { name: /^Nordstadt/ }).tap();
  await page.locator('.marker-card').getByRole('button', { name: /^Ohne Lauf/ }).tap();
  await page.waitForSelector('.bench');
  await page.waitForFunction(() => ['houses', 'dots'].some((s) => window.__field.all(s).length > 0), null, { timeout: 15000 });
  await page.waitForTimeout(800);
  const cdp = await context.newCDPSession(page);
  const touch = (type, pts) => cdp.send('Input.dispatchTouchEvent', { type, touchPoints: pts.map(([x, y], id) => ({ x, y, id })) });
  const centre = () => page.evaluate(() => window.__fmMap.getCenter().toArray().join());
  const choose = async (name) => { await page.locator('.bench-tool').tap(); await page.waitForTimeout(300); await page.getByRole('radio', { name }).tap(); await page.waitForTimeout(400); };
  const said = () => page.evaluate(() => Number(document.querySelector('.bench-flash')?.textContent.replace(/\D/g, '') || 0));
  const [cx, cy] = await crowd(page);
  // Tippen by finger
  await page.touchscreen.tap(cx, cy);
  await page.waitForTimeout(300);
  ok(await page.evaluate(() => JSON.parse(window.__fmDiag()).counters['marking.tap']) === 1, 'finger: a tap marks');
  // Lasso by finger
  await choose('Lasso');
  const was = await centre();
  const loop = Array.from({ length: 30 }, (_, i) => [cx + 80 * Math.cos((i / 29) * 2 * Math.PI), cy + 80 * Math.sin((i / 29) * 2 * Math.PI)]);
  await touch('touchStart', [loop[0]]);
  await page.waitForTimeout(260);
  ok(await page.locator('.map .fm-arm.on').count() === 1, 'finger: resting a moment, it is taken by the tool (the ring)');
  for (const p of loop.slice(1)) await touch('touchMove', [p]);
  await touch('touchEnd', []);
  await page.waitForTimeout(400);
  const lassoed = await said();
  ok(lassoed >= 2 && await centre() === was, `finger: a loop of the lasso sets the houses in it, the map stays (${lassoed})`);
  // Wischen by finger: a wide see-through stroke while drawing, then the houses along it
  await choose('Wischen');
  const line = Array.from({ length: 20 }, (_, i) => [60 + i * 14, cy + 40]);
  await touch('touchStart', [line[0]]);
  await page.waitForTimeout(260);
  for (const p of line.slice(1, 15)) await touch('touchMove', [p]);
  await page.waitForTimeout(150);
  const stroke = await page.evaluate(([x, y]) => {
    const el = document.querySelector('.map canvas.fm-ink'); if (!el) return null;
    const r = el.getBoundingClientRect(); const k = el.width / r.width;
    const a = (px, py) => el.getContext('2d').getImageData(Math.round((px - r.x) * k), Math.round((py - r.y) * k), 1, 1).data[3];
    return { on: a(x, y), beside: a(x, y + 16), away: a(x, y + 40), opacity: getComputedStyle(el).opacity };
  }, [line[8][0], line[8][1]]);
  ok(stroke && stroke.on > 0 && stroke.beside > 0 && stroke.away === 0 && Number(stroke.opacity) < 0.6, `finger: Wischen is a wide see-through stroke (${JSON.stringify(stroke)})`);
  for (const p of line.slice(15)) await touch('touchMove', [p]);
  await touch('touchEnd', []);
  await page.waitForTimeout(400);
  ok(await page.evaluate(() => JSON.parse(window.__fmDiag()).counters['marking.brush']) === 1 && await centre() === was, 'finger: Wischen sets the houses along it, the map stays');
  // and the next tap is one: the stroke before it took nothing of it along
  await choose('Tippen');
  await page.touchscreen.tap(cx, cy);
  await page.waitForTimeout(300);
  ok(await page.evaluate(() => JSON.parse(window.__fmDiag()).counters['marking.tap']) === 2, 'finger: a tap right after a stroke marks');
  await choose('Wischen');
  // a finger that moves at once moves the map, and sets nothing
  const flashes = await page.locator('.bench-flash').getAttribute('data-seq');
  await touch('touchStart', [[200, 380]]);
  for (let i = 1; i <= 10; i++) await touch('touchMove', [[200 + i * 8, 380 + i * 6]]);
  await touch('touchEnd', []);
  await page.waitForTimeout(400);
  const moved = await centre();
  ok(moved !== was && await page.locator('.bench-flash').getAttribute('data-seq') === flashes, 'finger: moving at once, it moves the map and sets nothing');
  // a second finger while a stroke is drawn: the stroke is let go (nothing set) and the two fingers move the map
  await choose('Wischen');
  const flashSeq = () => page.evaluate(() => document.querySelector('.bench-flash')?.dataset.seq ?? null);
  const seq2 = await flashSeq();
  const before2 = await centre();
  await touch('touchStart', [[120, cy + 60]]);
  await page.waitForTimeout(260);
  for (let i = 1; i <= 4; i++) await touch('touchMove', [[120 + i * 12, cy + 60]]);
  await touch('touchStart', [[168, cy + 60], [260, cy + 60]]);
  for (let i = 1; i <= 8; i++) await touch('touchMove', [[168 + i * 10, cy + 60 + i * 8], [260 + i * 10, cy + 60 + i * 8]]);
  await touch('touchEnd', []);
  await page.waitForTimeout(400);
  const seq3 = await flashSeq();
  const after2 = await centre();
  ok(after2 !== before2 && seq3 === seq2, `finger: a second finger lets the stroke go and the two move the map (${before2 === after2 ? 'map stayed' : 'moved'}, ${seq2} -> ${seq3})`);
  // and one finger moves the map again afterwards (the tool gave the map back, it does not keep it)
  await touch('touchStart', [[200, 420]]);
  for (let i = 1; i <= 10; i++) await touch('touchMove', [[200 - i * 8, 420 - i * 6]]);
  await touch('touchEnd', []);
  await page.waitForTimeout(400);
  const after3 = await centre();
  ok(after3 !== after2, 'finger: after that one finger moves the map again');
  // two fingers from the start move the map too
  await touch('touchStart', [[150, 400], [250, 400]]);
  for (let i = 1; i <= 8; i++) await touch('touchMove', [[150 + i * 10, 400 + i * 8], [250 + i * 10, 400 + i * 8]]);
  await touch('touchEnd', []);
  await page.waitForTimeout(400);
  ok(await centre() !== after3, 'finger: two fingers move the map while a stroke tool is in the hand');
  ok(errors.length === 0, `finger: no errors: ${errors.join(' | ')}`);
  await context.close();
}

// 14. Strecke (as in v5, FEATURES.md P10): street pieces tapped one after another, the way between them along the streets shown with its houses
//     before anything is set; a line over the bench says how many houses and metres; "Setzen" sets it all in one step (taken back
//     as one); the same piece again takes it back, Escape lets the Strecke go.
{
  const { context, page, errors } = await open(1280, 800, 'Mitglied', false, { alone: true });
  await work(page);
  await page.evaluate(() => window.__fmMap.jumpTo({ zoom: window.__fmMap.getZoom() + 0.6 }));
  await page.waitForTimeout(700);
  await page.keyboard.press('s');
  ok((await tool(page)) === 'Werkzeug: Strecke', 'strecke: S takes it');
  const line = () => page.locator('.walk-pill .walk-count').textContent();
  ok(/Straße oder Häuser antippen/.test(await line()), `strecke: the line says what to do (${await line()})`);
  // the middle of every street piece on screen, and how many keys the map shows as part of the Strecke
  const pieces = await page.evaluate(() => {
    const m = window.__fmMap; const c = m.getCanvas().getBoundingClientRect(); const seen = new Map();
    for (const f of m.queryRenderedFeatures({ layers: ['streets-line'] })) {
      if (seen.has(f.id) || f.geometry.type !== 'LineString') continue;
      const xs = f.geometry.coordinates.map((p) => m.project(p)); let len = 0;
      for (let i = 1; i < xs.length; i++) len += Math.hypot(xs[i].x - xs[i - 1].x, xs[i].y - xs[i - 1].y);
      let half = len / 2, at = xs[0];
      for (let i = 1; i < xs.length; i++) {
        const d = Math.hypot(xs[i].x - xs[i - 1].x, xs[i].y - xs[i - 1].y);
        if (half <= d) { const t = d ? half / d : 0; at = { x: xs[i - 1].x + t * (xs[i].x - xs[i - 1].x), y: xs[i - 1].y + t * (xs[i].y - xs[i - 1].y) }; break; }
        half -= d;
      }
      if (at.x > 500 && at.x < c.width - 60 && at.y > 120 && at.y < c.height - 160 && len > 20) seen.set(f.id, [c.x + at.x, c.y + at.y]);
    }
    return [...seen.entries()];
  });
  const hinted = () => page.evaluate(() => {
    const m = window.__fmMap; const n = { streets: 0, houses: 0 };
    n.streets = new Set(m.querySourceFeatures('fm-hint').map((f) => f.id)).size;
    for (const s of ['houses', 'dots']) n.houses += window.__field.all(s).filter((f) => f.hint).length;
    return n;
  });
  ok(pieces.length > 4, `strecke: street pieces on screen (${pieces.length})`);
  const [, a] = pieces[Math.floor(pieces.length / 2)];
  const b = pieces.map(([, p]) => p).find((p) => Math.hypot(p[0] - a[0], p[1] - a[1]) > 180 && Math.hypot(p[0] - a[0], p[1] - a[1]) < 320);
  await page.mouse.click(a[0], a[1]);
  await page.waitForTimeout(300);
  const one = await hinted();
  ok(/Endpunkt antippen/.test(await line()) && one.streets === 1, `strecke: one piece is shown and asks for the other end (${await line()}, ${JSON.stringify(one)})`);
  ok(await page.locator('.walk-set').isDisabled(), 'strecke: one piece alone is not set yet');
  // the same piece again takes it back
  await page.mouse.click(a[0], a[1]);
  await page.waitForTimeout(300);
  ok((await hinted()).streets === 0 && await page.locator('.walk-set').count() === 0, 'strecke: the same piece again takes it back');
  // the keys the map shows as the Strecke, and their status (nobody else marks here: what changes is the Strecke's)
  const wayKeys = () => page.evaluate(() => {
    const m = window.__fmMap; const out = [...new Set(m.querySourceFeatures('fm-hint').map((f) => f.id))].map((key) => ['streets', key]);
    for (const f of window.__field.all('houses')) if (f.hint) out.push(['houses', f.key]);
    return out;
  });
  const states = (list) => page.evaluate((list) => list.map(([source, id]) => window.__field.state(source, id).s ?? 0), list);
  await page.mouse.click(a[0], a[1]);
  await page.mouse.click(b[0], b[1]);
  await page.waitForTimeout(400);
  const way = await hinted();
  const said = await line();
  const m = /(\d+) Häuser · (\d+) m/.exec(said);
  ok(m && way.streets >= 3 && Number(m[1]) === way.houses && Number(m[2]) >= way.streets * 5, `strecke: the way runs along the streets between the two, with a line (${said}, ${JSON.stringify(way)})`);
  const keys = await wayKeys();
  const before = await states(keys);
  await page.waitForTimeout(300);
  ok(JSON.stringify(await states(keys)) === JSON.stringify(before) && before.some((s) => s === 0), 'strecke: nothing of it is set before "Setzen"');
  await page.getByRole('button', { name: 'Setzen' }).click();
  await page.waitForTimeout(500);
  const set = await states(keys);
  ok(keys.length >= way.streets + Number(m?.[1] ?? 0) && set.every((s) => s === set[0] && s !== 0) && (await hinted()).streets === 0, `strecke: "Setzen" sets the way and its houses (${keys.length} keys: ${[...new Set(set)].join()})`);
  ok(/antippen/.test(await line()), 'strecke: and starts a new one');
  await page.keyboard.press('Control+z');
  await page.waitForTimeout(500);
  ok(JSON.stringify(await states(keys)) === JSON.stringify(before), 'strecke: one step back takes all of it back');
  // the way back of the device takes one tap after the other, and marks on
  await page.mouse.click(a[0], a[1]);
  await page.mouse.click(b[0], b[1]);
  await page.waitForTimeout(400);
  const gone = async (text) => {
    await page.goBack({ waitUntil: 'commit' }).catch(() => {});
    return page.waitForFunction((t) => document.querySelector('.walk-pill .walk-count')?.textContent.includes(t), text, { timeout: 2000 }).then(() => true, () => false);
  };
  ok(await gone('Endpunkt antippen'), 'strecke: the way back takes the last tap');
  ok(await gone('Straße oder Häuser antippen') && (await tool(page)) === 'Werkzeug: Strecke', 'strecke: then the first, the tool stays');
  await page.waitForTimeout(300);
  // Escape lets a Strecke go
  await page.mouse.click(a[0], a[1]);
  await page.mouse.click(b[0], b[1]);
  await page.waitForTimeout(300);
  await page.keyboard.press('Escape');
  await page.waitForTimeout(300);
  ok((await hinted()).streets === 0 && JSON.stringify(await states(keys)) === JSON.stringify(before), 'strecke: Escape lets it go, nothing set');
  // a tap on a street right beside a house takes the street, not the house (Strecke cares for streets, v5)
  await page.evaluate(() => window.__fmMap.jumpTo({ zoom: 16.15 }));
  await page.waitForTimeout(700);
  const beside = await page.evaluate(() => {
    const m = window.__fmMap; const c = m.getCanvas().getBoundingClientRect(); let best = null;
    const centres = m.queryRenderedFeatures({ layers: ['houses-fill'] }).map((f) => { const r = f.geometry.coordinates[0].map((p) => m.project(p)); return { x: r.reduce((a, p) => a + p.x, 0) / r.length, y: r.reduce((a, p) => a + p.y, 0) / r.length }; });
    for (const f of m.queryRenderedFeatures({ layers: ['streets-line'] })) {
      const xs = f.geometry.coordinates.map((p) => m.project(p));
      for (const h of centres) for (let i = 1; i < xs.length; i++) {
        const [a, b] = [xs[i - 1], xs[i]]; const dx = b.x - a.x, dy = b.y - a.y; const l2 = dx * dx + dy * dy || 1;
        const t = Math.max(0.2, Math.min(0.8, ((h.x - a.x) * dx + (h.y - a.y) * dy) / l2)); const q = { x: a.x + t * dx, y: a.y + t * dy };
        const d = Math.hypot(h.x - q.x, h.y - q.y);
        if (d > 6 && d < 21 && q.x > 500 && q.x < c.width - 60 && q.y > 120 && q.y < c.height - 160 && (!best || d < best.d)) best = { d, x: c.x + q.x, y: c.y + q.y };
      }
    }
    return best;
  });
  ok(beside, `strecke: a street right beside a house on screen (${beside && Math.round(beside.d)} px)`);
  if (beside) {
    await page.mouse.click(beside.x, beside.y);
    await page.waitForTimeout(300);
    ok(/Endpunkt antippen/.test(await line()) && (await hinted()).streets === 1, `strecke: a tap on the street beside a house takes the street (${await line()})`);
    await page.keyboard.press('Escape');
  }
  await shot(page, 'strecke-1280');
  ok(errors.length === 0, `strecke: no errors: ${errors.join(' | ')}`);
  await context.close();
}

// 15. the choices of the tools (FEATURES.md P10, as in v5): over the unfolded tools; a tap on a street takes the whole street between two
//     crossings with its houses ("+ Häuser"), or only the street; "Nur mit Häusern" leaves streets without houses out and does not draw
//     them; the width of Wischen; Wischen shows what it takes while the finger is on the map, and the stroke fades after; kept on reload.
{
  const { context, page, errors } = await open(1280, 800, 'Mitglied');
  await work(page);
  await page.evaluate(() => window.__fmMap.jumpTo({ zoom: 17.7 }));
  await page.waitForTimeout(700);
  await page.locator('.bench-tool').click();
  await page.waitForTimeout(400);
  const opts = page.locator('.tool-options');
  ok(await opts.isVisible(), 'options: over the unfolded tools');
  const pressed = (name) => page.locator('.tool-opt', { hasText: name }).getAttribute('aria-pressed');
  const brush = () => page.locator('.tool-opt', { hasText: 'Strich' }).textContent();
  ok(await pressed('+ Häuser') === 'true' && await pressed('Nur mit Häusern') === 'false' && /Mittel/.test(await brush()), 'options: as in v5 at first (+ Häuser, all streets, Mittel)');
  await page.getByRole('radio', { name: 'Tippen' }).click();
  await page.waitForTimeout(300);
  ok(!(await opts.isVisible()), 'options: fold with the tools');
  // the streets on screen, by their street between crossings (its pieces, end to end)
  const pieces = () => page.evaluate(() => {
    const m = window.__fmMap; const c = m.getCanvas().getBoundingClientRect(); const out = [];
    for (const f of m.queryRenderedFeatures({ layers: ['streets-line'] })) {
      const xs = f.geometry.coordinates.map((p) => m.project(p)); const a = xs[0], b = xs[xs.length - 1];
      const mid = { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 };
      const mates = window.__field.street(f.id); const group = Math.min(...mates.map((p) => p.key));
      if (mid.x > 500 && mid.x < c.width - 60 && mid.y > 120 && mid.y < c.height - 160 && mates.length >= 3) out.push({ group, mates: mates.map((p) => p.key), x: c.x + mid.x, y: c.y + mid.y, s: mates.map((p) => p.s) });
    }
    return out;
  });
  const flashSeq = () => page.evaluate(() => document.querySelector('.bench-flash')?.dataset.seq ?? null);
  const stateOf = (ids) => page.evaluate((ids) => ids.map((id) => window.__field.state('streets', id).s ?? 0), ids);
  const fresh = (await pieces()).filter((p) => p.s.every((x) => x === 0));
  ok(fresh.length >= 2, `options: open streets of several pieces on screen (${fresh.length})`);
  // what a tap set, exactly: taken back with one step back (the others of the try-out mark houses now and then; those stay)
  const houseStates = () => page.evaluate(() => Object.fromEntries(window.__field.all('houses').map((f) => [f.key, f.s])));
  const tapAndTakeBack = async (st) => {
    await page.mouse.click(st.x, st.y);
    await page.waitForTimeout(400);
    const [pieces, set] = [await stateOf(st.mates), await houseStates()];
    await page.keyboard.press('Control+z');
    await page.waitForTimeout(400);
    const back = await houseStates();
    return { pieces, houses: Object.keys(set).filter((id) => set[id] === 1 && back[id] === 0).length };
  };
  const groups = [...new Map(fresh.map((p) => [p.group, p])).values()];
  let took = null;
  for (const g of groups.slice(0, 6)) { const t = await tapAndTakeBack(g); if (!took || t.houses > took.houses) took = { ...t, n: g.mates.length }; if (t.houses >= 1) break; }
  ok(took && took.pieces.every((x) => x === 1) && took.houses >= 1, `options: a tap takes the whole street (${took?.n} pieces: ${took?.pieces.join('')}) with its houses (${took?.houses})`);
  // without the houses: only the street
  await page.locator('.bench-tool').click();
  await page.waitForTimeout(300);
  await page.locator('.tool-opt', { hasText: '+ Häuser' }).click();
  ok(await pressed('+ Häuser') === 'false', 'options: "+ Häuser" off');
  await page.keyboard.press('Escape');
  await page.waitForTimeout(300);
  let none = { houses: 0, pieces: [] };
  for (const g of groups.slice(0, 6)) { const t = await tapAndTakeBack(g); none = { houses: none.houses + t.houses, pieces: [...none.pieces, ...t.pieces] }; }
  ok(none.pieces.every((x) => x === 1) && none.houses === 0, `options: without "+ Häuser" only the streets (${none.pieces.length} pieces, ${none.houses} houses)`);
  // only streets with houses: the try-out has none without, so here only that it is kept and nothing goes missing (that streets without
  // houses are left out and not drawn is checked in Rust: fm-tiles)
  const drawn = () => page.evaluate(() => new Set(window.__fmMap.queryRenderedFeatures({ layers: ['streets-line'] }).map((f) => f.id)).size);
  const all = await drawn();
  await page.locator('.bench-tool').click();
  await page.waitForTimeout(300);
  await page.locator('.tool-opt', { hasText: 'Nur mit Häusern' }).click();
  await page.waitForTimeout(600);
  ok(await pressed('Nur mit Häusern') === 'true' && await drawn() === all && all > 0, `options: "Nur mit Häusern" on, every street of the try-out has houses (${all})`);
  await page.locator('.tool-opt', { hasText: 'Nur mit Häusern' }).click();
  await page.waitForTimeout(300);
  // the width of Wischen: Breit reaches farther than Mittel; the houses it takes light up while the finger is down; the stroke fades after
  await page.locator('.tool-opt', { hasText: 'Strich' }).click();
  ok(/Breit/.test(await brush()), `options: Strich takes the next width (${await brush()})`);
  await page.getByRole('radio', { name: 'Wischen' }).click();
  await page.waitForTimeout(300);
  const y0 = 300;
  const line = Array.from({ length: 16 }, (_, i) => [560 + i * 14, y0]);
  await page.mouse.move(line[0][0], line[0][1]);
  await page.mouse.down();
  await page.waitForTimeout(260);
  for (const [x, y] of line.slice(1)) await page.mouse.move(x, y);
  await page.waitForTimeout(200);
  const live = await page.evaluate(([x, y]) => {
    const el = document.querySelector('.map canvas.fm-ink'); const r = el.getBoundingClientRect(); const k = el.width / r.width;
    const a = (py) => el.getContext('2d').getImageData(Math.round((x - r.x) * k), Math.round((py - r.y) * k), 1, 1).data[3];
    const m = window.__fmMap; let lit = new Set(m.querySourceFeatures('fm-hint').map((f) => f.id)).size;
    lit += window.__field.all('houses').filter((f) => f.hint).length;
    return { far: a(y + 30), away: a(y + 44), lit };
  }, [line[8][0], y0]);
  ok(live.far > 0 && live.away === 0, `options: Breit reaches farther (${JSON.stringify(live)})`);
  ok(live.lit > 0, `options: what the stroke takes lights up while the finger is down (${live.lit})`);
  await page.mouse.up();
  await page.waitForTimeout(150);
  const fading = await page.evaluate(() => document.querySelector('.map canvas.fm-ink')?.classList.contains('fading'));
  await page.waitForTimeout(900);
  const gone = await page.evaluate(() => { const el = document.querySelector('.map canvas.fm-ink'); const d = el.getContext('2d').getImageData(0, 0, el.width, el.height).data; for (let i = 3; i < d.length; i += 4) if (d[i]) return false; return true; });
  ok(fading && gone, `options: the stroke fades after lifting (${fading}, then ${gone ? 'gone' : 'still there'})`);
  // kept on the device
  await page.reload();
  await page.waitForSelector('#splash', { state: 'detached' });
  await page.getByText('Mitglied', { exact: true }).first().click();
  await page.waitForFunction(() => window.__fmMap && document.querySelector('.map canvas'));
  await page.waitForTimeout(900);
  await work(page);
  await page.locator('.bench-tool').click();
  await page.waitForTimeout(300);
  ok(/Breit/.test(await brush()) && await pressed('+ Häuser') === 'false', 'options: kept on reload');
  ok(errors.length === 0, `options: no errors: ${errors.join(' | ')}`);
  await context.close();
}

// 16. the page of a Lauf (FEATURES.md P6, U12): a Lauf under way opens its page, not the map: where, since when, how many houses and people,
//     who set how many. The Leitung counts people, chooses who may join, hands on a link to join, and ends it.
{
  const { context, page, errors } = await open(390, 844, 'Leitung der Aktion');
  await context.grantPermissions(['clipboard-read', 'clipboard-write']);
  await page.evaluate(() => { delete Navigator.prototype.share; });
  await tile(page, 'Läufe');
  await page.locator('.page .list-item').first().click();
  await page.locator('.lauf-sheet').waitFor();
  const title = await page.locator(':is(.sheet.open, .shell ~ .page) h2').first().textContent();
  ok(/^Lauf in /.test(title.trim()), `lauf: a Lauf under way opens its page (${title.trim()})`);
  const stats = await page.locator('.lauf-sheet .stat').allTextContents();
  ok(stats.length === 3 && /Häuser/.test(stats[0]) && /Personen/.test(stats[1]), `lauf: its numbers (${stats.join(' | ')})`);
  // who set how many: from the marks of the Gebiet, which the page fetches (the Leitung does not work there)
  const houses = Number(stats[0].replace(/\D/g, ''));
  const listed = await page.waitForFunction(() => document.querySelectorAll('.lauf-sheet ul[aria-label="Wer hat wie viel"] .list-item').length > 0, null, { timeout: 5000 }).then(() => true, () => false);
  const rows = await page.locator('.lauf-sheet ul[aria-label="Wer hat wie viel"] .list-item').allTextContents();
  ok(houses === 0 || (listed && rows.every((r) => /\d+ (Haus|Häuser)$/.test(r.trim()))), `lauf: who set how many (${houses} houses: ${rows.join(' | ')})`);
  const people = Number(stats[1].replace(/\D/g, ''));
  await page.getByRole('button', { name: 'Eine Person mehr' }).click();
  await page.waitForTimeout(400);
  const after = Number((await page.locator('.lauf-sheet .stat').nth(1).textContent()).replace(/\D/g, ''));
  ok(after === people + 1, `lauf: one more person counted (${people} -> ${after})`);
  // for those let in alone, by a link the Leitung hands on (here: copied); it holds an invitation code after "#", which no server sees
  await page.locator('.lauf-sheet').getByRole('radio', { name: 'Eingeladene' }).click();
  await page.locator('.acts button[aria-label="Link teilen"]:enabled').click();
  await page.waitForTimeout(600);
  const link = await page.evaluate(() => navigator.clipboard.readText());
  ok(/#code=[A-Z0-9]{5}-[A-Z0-9]{5}$/.test(link) && !link.includes('?'), `lauf: the link to join holds the code after # (${link.replace(/code=.*/, 'code=…')})`);
  // the same link as a QR code; it stays while others mark and the numbers above it change
  await page.locator('.lauf-join button:not([aria-busy])', { hasText: 'QR-Code zeigen' }).click();
  await page.getByRole('img', { name: 'QR-Code der Einladung' }).waitFor({ timeout: 3000 });
  const shown = async () => (await page.locator('.lauf-join .code-text').textContent()).trim();
  ok(link.endsWith(`#code=${await shown()}`), 'lauf: the QR code holds the link that was shared');
  await shot(page, 'lauf');
  // a Lauf ends after asking
  await page.getByRole('button', { name: 'Lauf beenden' }).click();
  await page.waitForTimeout(3000);
  ok(await page.locator('.dialog.open').count() === 1, 'lauf: the question stays open while others mark');
  await page.locator('.dialog.open').getByRole('button', { name: 'Beenden' }).click();
  const ended = await page.waitForFunction(() => / bis /.test(document.querySelector('.lauf-sheet .body')?.textContent ?? ''), null, { timeout: 5000 }).then(() => true, () => false);
  ok(ended && await page.getByRole('button', { name: 'Lauf beenden' }).count() === 0, 'lauf: ended, it says until when');
  // gone on with (D1): within a day it runs again, what was marked since counts with it
  await page.getByRole('button', { name: 'Fortsetzen' }).click();
  const again = await page.waitForFunction(() => /^seit /.test(document.querySelector('.lauf-sheet .body')?.textContent ?? ''), null, { timeout: 5000 }).then(() => true, () => false);
  ok(again && await page.getByRole('button', { name: 'Lauf beenden' }).count() === 1, 'lauf: an ended Lauf is gone on with');
  await page.getByRole('button', { name: 'Lauf beenden' }).click();
  await page.locator('.dialog.open').getByRole('button', { name: 'Beenden' }).click();
  await page.waitForFunction(() => / bis /.test(document.querySelector('.lauf-sheet .body')?.textContent ?? ''), null, { timeout: 5000 });
  // and from the button at the bottom: the Gebiet offers to go on with it
  await page.keyboard.press('Escape');
  await page.waitForTimeout(300);
  await page.keyboard.press('Escape');
  await page.waitForTimeout(300);
  await page.getByRole('button', { name: 'Markieren' }).click();
  await page.locator('.marker-card').getByRole('button', { name: /^Nordstadt/ }).click();
  ok(await page.locator('.marker-card').getByRole('button', { name: /^Weitermachen/ }).count() === 1, 'lauf: the button at the bottom offers to go on with it');
  await page.locator('.marker-card').getByRole('button', { name: /^Weitermachen/ }).click();
  await page.waitForSelector('.bench');
  await page.locator('.bench-ring').click();
  await page.locator(':is(.sheet.open, .shell ~ .page)').getByRole('button', { name: 'Lauf ansehen' }).click();
  await page.locator('.lauf-sheet').waitFor();
  ok(await page.getByRole('button', { name: 'Lauf beenden' }).count() === 1 && await page.locator('.lauf-sheet').getByRole('button', { name: 'Mitmachen' }).count() === 0, 'lauf: it runs again, and the person is out with it');
  await page.keyboard.press('Escape');
  await page.keyboard.press('Escape');
  await page.getByRole('button', { name: 'Fertig' }).click();
  // the link is an invitation as a guest of this Lauf, listed with the Gebiet by its name
  await page.keyboard.press('Escape');
  await page.waitForTimeout(300);
  await tile(page, 'Team');
  await page.waitForSelector('.page');
  const linkRow = await page.locator('ul[aria-label="Offene Einladungen"] .list-item', { hasText: 'Gast im Lauf' }).first().textContent({ timeout: 5000 }).catch(() => '');
  ok(/Lauf in Nordstadt/.test(linkRow), `lauf: the link is listed as an invitation into the Lauf, by the name of its Gebiet (${linkRow})`);
  ok(errors.length === 0, `lauf: no errors: ${errors.join(' | ')}`);
  // whoever comes next on this device gets nothing of it: another person in the same Lauf makes a link of their own
  await page.keyboard.press('Escape');
  await page.keyboard.press('Escape');
  const intoLauf = async () => {
    await tile(page, 'Läufe');
    await page.locator('.under .page .list-item').first().click();
    await page.locator('.lauf-join button:not([aria-busy])', { hasText: 'QR-Code zeigen' }).click();
    await page.locator('.lauf-join .code-text').waitFor();
    return shown();
  };
  const mine = await intoLauf();
  // back to the map: from the Lauf to the list, from the list to the map
  await page.keyboard.press('Escape');
  await page.locator('.lauf-sheet').waitFor({ state: 'detached' });
  await page.keyboard.press('Escape');
  await page.locator('.under .page').waitFor({ state: 'detached' });
  await page.getByRole('searchbox', { name: 'Suchen oder Befehl' }).fill('Aktion verlassen');
  await page.getByRole('button', { name: /^Aktion verlassen/ }).first().click();
  await page.getByText('Mitglied', { exact: true }).first().click();
  await page.waitForFunction(() => window.__fmMap && document.querySelector('.map canvas'));
  ok(await intoLauf() !== mine, 'lauf: the next person on the device does not hand on the link of the one before');
  await context.close();
}

// 17. inviting (FEATURES.md P5): the team page lists people and open invitations and leads to one screen with the whole choice to be seen
//     (whom, where to, how long), said in a sentence. The link is made when it is first shared, copied or shown, once per choice.
{
  const { context, page, errors } = await open(360, 740, 'Leitung der Aktion');
  await context.grantPermissions(['clipboard-read', 'clipboard-write']);
  const openInvite = async (p) => {
    await tile(p, 'Team');
    await p.waitForSelector('.page');
    await p.locator('.page').getByRole('button', { name: 'Einladen' }).click();
    await p.locator('.invite').waitFor();
  };
  // (a number and its unit stay on one line: the space between them does not break)
  const plain = (text) => text.replace(/\u00a0/g, ' ');
  const says = async (p) => plain(await p.locator('.invite-says').textContent());
  const choices = async (p, name) => (await p.getByRole('radiogroup', { name }).getByRole('radio').allTextContents()).map(plain);
  const pick = (name, option) => page.getByRole('radiogroup', { name }).getByRole('radio', { name: option }).click();
  const back = async () => { await page.locator('.shell ~ .page').getByRole('button', { name: 'Zurück' }).click(); await page.waitForTimeout(300); };
  const openOnes = page.locator('.under ul[aria-label="Offene Einladungen"] .list-item');
  const copied = async () => { await page.waitForTimeout(400); return page.evaluate(() => navigator.clipboard.readText()); };
  await openInvite(page);
  ok(await says(page) === 'Mitglieder in Nord, 1 Woche gültig', `invite: who changes nothing invites members for a week (${await says(page)})`);
  ok((await choices(page, 'Wer')).join('|') === 'Mitglieder|Helfer|Leitung|Zuschauer', `invite: whom, to be seen at once (${await choices(page, 'Wer')})`);
  const places = await choices(page, 'Wohin');
  ok(places.join('|') === 'Nord|Süd', `invite: where to (${places})`);
  ok((await choices(page, 'Link gilt')).join('|') === '1 Tag|3 Tage|1 Woche|4 Wochen', `invite: how long (${await choices(page, 'Link gilt')})`);
  await back();
  const before = await openOnes.count();
  await page.locator('.page').getByRole('button', { name: 'Einladen' }).click();
  // the form stays the one it was with every tap (a long list unfolded or searched in would fold again, and the focus would be gone)
  await page.locator('.invite ul').evaluate((el) => { el.dataset.kept = 'yes'; });
  await pick('Wohin', 'Süd');
  ok(await page.locator('.invite ul').getAttribute('data-kept') === 'yes', 'invite: choosing a place does not build the form anew');
  await pick('Wer', 'Leitung');
  ok(await says(page) === 'Leitung in Süd, für eine Person, 1 Woche gültig', `invite: the place stays when somebody else is chosen (${await says(page)})`);
  const choice = () => page.getByRole('radio', { name: 'Zuschauer' }).boundingBox().then((b) => Math.round(b.y));
  const stood = await choice();
  await pick('Wer', 'Mitglieder');
  await page.waitForTimeout(300);
  const short = await choice();
  await pick('Wer', 'Helfer');
  await page.waitForTimeout(300);
  ok(short === stood && await choice() === stood, `invite: the tiles stay under the finger when another is tapped (${stood}, ${short}, ${await choice()})`);
  const helpers = await says(page);
  ok((await choices(page, 'Link gilt')).length === 0, 'invite: how long the Abhol-Link holds is not asked');
  await pick('Wer', 'Leitung');
  ok(helpers === 'Helfer in der ganzen Aktion, für alle derselbe Link' && await says(page) === 'Leitung in Süd, für eine Person, 1 Woche gültig', `invite: who has only the whole Aktion does not take the place along (${helpers}, then ${await says(page)})`);
  await pick('Link gilt', '4 Wochen');
  await shot(page, 'invite-choice');
  const acts = page.locator('.shell ~ .page .acts');
  await acts.getByRole('button', { name: 'Link kopieren' }).click();
  const link = await copied();
  ok(/#code=[A-Z0-9]{5}-[A-Z0-9]{5}$/.test(link), 'invite: one tap copies the link');
  // the share sheet of a phone: what it gets, and closing it is no failure
  await page.evaluate(() => { Navigator.prototype.share = async (what) => { window.__shared = what; throw new DOMException('closed', 'AbortError'); }; });
  await acts.getByRole('button', { name: 'Teilen' }).click();
  await page.waitForTimeout(300);
  ok((await page.evaluate(() => window.__shared.url)) === link, 'invite: sharing hands on the same link, no second invitation');
  ok(await page.locator('.snackbar.open').count() === 0, 'invite: closing the share sheet is not told as a failure');
  // a browser that wants a fresh tap: the link is there, and one more tap does it
  await page.evaluate(() => { Navigator.prototype.share = undefined; window.__write = Clipboard.prototype.writeText; Clipboard.prototype.writeText = async () => { throw new DOMException('no tap', 'NotAllowedError'); }; });
  await acts.getByRole('button', { name: 'Teilen' }).click();
  await page.locator('.snackbar.open', { hasText: 'Der Link ist bereit.' }).waitFor({ timeout: 3000 }).catch(() => {});
  await page.evaluate(() => { Clipboard.prototype.writeText = window.__write; navigator.clipboard.writeText(''); });
  await page.locator('.snackbar.open').getByRole('button', { name: 'Teilen' }).click({ timeout: 3000 }).catch(() => {});
  ok(await copied() === link, 'invite: when the browser wants a fresh tap, the bar offers it');
  await acts.getByRole('button', { name: 'QR-Code zeigen' }).click();
  ok(await page.getByRole('img', { name: 'QR-Code der Einladung' }).isVisible() && await page.locator('.invite [role="radiogroup"]').count() === 0, 'invite: the QR code is a step of its own');
  const code = (await page.locator('.invite-code').textContent()).trim();
  ok(link.endsWith(`#code=${code}`), 'invite: with its code below');
  await page.locator('.invite-code').click();
  ok(await copied() === code, 'invite: a tap on the code copies it');
  await back();
  ok(await says(page) === 'Leitung in Süd, für eine Person, 4 Wochen gültig' && await choices(page, 'Wer').then((c) => c.length) === 4, 'invite: one step back, and the choice is as it was');
  ok((await choices(page, 'Wohin'))[0] === 'Ganze Aktion', 'invite: who leads may lead the whole Aktion');
  await pick('Wohin', 'Ganze Aktion');
  ok(await says(page) === 'Leitung in der ganzen Aktion, für eine Person, 4 Wochen gültig', `invite: the whole Aktion (${await says(page)})`);
  await acts.getByRole('button', { name: 'Link kopieren' }).click();
  ok(![link, ''].includes(await copied()), 'invite: another choice, another link');
  await pick('Wohin', 'Süd');
  await acts.getByRole('button', { name: 'Link kopieren' }).click();
  ok(await copied() === link, 'invite: back at a choice, its link is still the same');
  // a link for one person was handed on: one tap makes the next
  await page.getByRole('button', { name: 'Link für die nächste Person' }).click();
  await page.waitForTimeout(400);
  await acts.getByRole('button', { name: 'Link kopieren' }).click();
  ok(![link, ''].includes(await copied()), 'invite: the next person gets an own link');
  await back();
  const rows = await openOnes.allTextContents();
  ok(rows.length === before + 3 && rows.some((r) => /Gruppenleitung.*Gruppe Süd/.test(r)) && rows.some((r) => /Leitung der Aktion.*ganze Aktion/.test(r)), `invite: one row for each link, none for a mere look (${rows.join(' / ')})`);
  // a tap on its row changes the name and how long it holds; a name leads the row
  const row = openOnes.filter({ hasText: 'Gruppenleitung' }).first();
  const until = (t) => /bis (.*)$/.exec(t)?.[1];
  const was = await row.textContent();
  await row.getByRole('button', { name: /^Einladung ändern/ }).click();
  const change = page.locator('.dialog.open');
  await change.getByLabel('Name').fill('Treppenhaus');
  await change.getByRole('radio', { name: '1 Tag' }).click();
  await change.getByRole('button', { name: 'Speichern' }).click();
  await page.waitForTimeout(400);
  const named = openOnes.filter({ hasText: 'Treppenhaus' });
  ok(await named.count() === 1 && until(await named.textContent()) !== until(was), `invite: named and holding for another time (${await named.textContent()})`);
  await named.getByRole('button', { name: 'Einladung zurückziehen' }).click();
  await page.waitForTimeout(400);
  ok(await openOnes.count() === before + 2, 'invite: withdrawn');
  // the Abhol-Link: another time, the same one again
  const abhollink = async () => {
    await page.evaluate(() => navigator.clipboard.writeText(''));
    await page.locator('.page').getByRole('button', { name: 'Einladen' }).click();
    await pick('Wer', 'Helfer');
    await acts.getByRole('button', { name: 'Link kopieren' }).click();
    const text = await copied();
    await shot(page, 'invite-abhollink');
    await back();
    return text;
  };
  const once = await abhollink();
  ok(/#code=/.test(once) && await abhollink() === once, 'invite: there is one Abhol-Link, whenever it is asked for');
  ok(await openOnes.count() === before + 3, 'invite: and one row for it');
  ok(errors.length === 0, `invite: no errors: ${errors.join(' | ')}`);
  await context.close();
  // on a computer the map and the list stay in reach beside it: something else opened over the QR code leads back to it, and a link that is
  // withdrawn or changed in the list is not shown or handed on any longer
  {
    const { context, page, errors } = await open(1280, 800, 'Leitung der Aktion');
    await page.locator('.rail-nav').getByRole('button', { name: 'Team' }).click();
    await page.locator('.panel').getByRole('button', { name: 'Einladen' }).click();
    const sheet = page.locator('.sheet.open');
    await sheet.getByRole('radio', { name: 'Süd' }).click();
    await sheet.getByRole('button', { name: 'QR-Code zeigen' }).click();
    const code = page.locator('.invite-code');
    const first = await code.textContent();
    await page.getByRole('button', { name: 'Markieren' }).click();
    await page.locator('.marker-card').getByRole('button', { name: /^Am Hang/ }).click();
    await page.locator('.marker-card').getByRole('button', { name: /^Lauf starten/ }).click();
    await page.waitForTimeout(300);
    ok(await code.count() === 0, 'invite, wide: another place over the QR code');
    await sheet.getByRole('button', { name: 'Zurück' }).click();
    await page.waitForTimeout(300);
    ok(await code.count() === 1 && await code.textContent() === first && await says(page) === 'Mitglieder in Süd, 1 Woche gültig', `invite, wide: back at the same QR code (${await says(page)})`);
    const open1 = page.locator('.panel ul[aria-label="Offene Einladungen"] .list-item');
    const rows = await open1.count();
    await open1.filter({ hasText: 'Süd' }).first().getByRole('button', { name: 'Einladung zurückziehen' }).click();
    await page.waitForTimeout(400);
    ok(await open1.count() === rows - 1 && await code.count() === 0 && await says(page) === 'Mitglieder in Süd, 1 Woche gültig' && await page.locator('.invite [role="radiogroup"]').count() > 0, 'invite, wide: withdrawn, its code is gone and the choice is there');
    await sheet.getByRole('button', { name: 'QR-Code zeigen' }).click();
    ok(await code.textContent() !== first, 'invite, wide: the next link is a new one');
    // the same for the link into a Lauf, on its page
    await sheet.getByRole('button', { name: 'Schließen' }).click();
    await page.locator('.rail-nav').getByRole('button', { name: 'Läufe' }).click();
    await page.locator('ul[aria-label="Gerade unterwegs"] .list-text').first().click();
    await page.locator('.rail-nav').getByRole('button', { name: 'Team' }).click();
    await page.locator('.lauf-join button:not([aria-busy])', { hasText: 'QR-Code zeigen' }).click();
    await page.locator('.lauf-join .code-text').waitFor();
    await open1.filter({ hasText: 'Gast im Lauf' }).first().getByRole('button', { name: 'Einladung zurückziehen' }).click();
    await page.locator('.lauf-join .code-text').waitFor({ state: 'detached', timeout: 3000 }).catch(() => {});
    ok(await page.locator('.lauf-join .code-text').count() === 0, 'lauf, wide: withdrawn, its code is gone from the page of the Lauf');
    ok(errors.length === 0, `invite, wide: no errors: ${errors.join(' | ')}`);
    await context.close();
  }
  // a Gruppenleitung hands out members and viewers of the own Gruppe only
  const lead = await open(390, 844, 'Gruppenleitung');
  await openInvite(lead.page);
  ok((await choices(lead.page, 'Wer')).join('|') === 'Mitglieder|Zuschauer' && await says(lead.page) === 'Mitglieder in Nord, 1 Woche gültig' && await lead.page.getByRole('radiogroup', { name: 'Wohin' }).count() === 0, `invite: a Gruppenleitung offers only what it may hand out, and one place is no choice (${await choices(lead.page, 'Wer')}, ${await says(lead.page)})`);
  await lead.context.close();
  // a member hands on the link to a Lauf that lets people in
  const member = await open(390, 844, 'Mitglied');
  await member.context.grantPermissions(['clipboard-read', 'clipboard-write']);
  await member.page.evaluate(() => { delete Navigator.prototype.share; });
  await tile(member.page, 'Läufe');
  await member.page.locator('.under .page .list-item').first().click();
  await member.page.locator('.acts button[aria-label="Link teilen"]:enabled').click();
  await member.page.waitForTimeout(600);
  ok(/#code=/.test(await member.page.evaluate(() => navigator.clipboard.readText())), 'invite: a member hands on the link to a Lauf');
  await member.context.close();
}

// 17b. the Läufe as a list (FEATURES.md P6): those under way first, and one the person may be in takes one tap to come along; one shut to them is
//      not in the list at all
{
  const { context, page, errors } = await open(360, 740, 'Mitglied');
  await tile(page, 'Läufe');
  await page.locator('ul[aria-label="Beendet"] .list-item').first().waitFor();
  const running = page.locator('ul[aria-label="Gerade unterwegs"] .list-item');
  const ended = page.locator('ul[aria-label="Beendet"] .list-item');
  ok(await ended.count() > 0 && await ended.getByRole('button', { name: /^Mitmachen/ }).count() === 0, 'laeufe: those that ended stand apart and offer nothing to join');
  const join = running.getByRole('button', { name: 'Mitmachen in Nordstadt' });
  ok(await join.count() === 1, `laeufe: coming along is offered (${(await running.allTextContents()).join(' / ')})`);
  await page.waitForTimeout(400);
  await shot(page, 'laeufe');
  // others mark in it all the time: the button under the finger stays the one it was
  await join.evaluate((el) => { el.dataset.kept = 'yes'; });
  await page.waitForTimeout(6000);
  ok(await join.getAttribute('data-kept') === 'yes', 'laeufe: the button stays while others mark');
  await running.filter({ hasText: 'Nordstadt' }).locator('.list-text').click();
  const main = page.locator('.shell ~ .page .acts button').last();
  ok(await main.getAttribute('aria-label') === 'Mitmachen', 'laeufe: a tap on the row opens its page, coming along is the main action there');
  await page.locator('.shell ~ .page').getByRole('button', { name: 'Zurück' }).click();
  await join.click();
  ok(await page.waitForSelector('.bench', { timeout: 5000 }).then(() => true, () => false), 'laeufe: one tap, and the person marks in it');
  // while marking, the way to the page of the Lauf is the progress on the bench
  await page.locator('.bench-ring').click();
  await page.locator(':is(.sheet.open, .shell ~ .page)').getByRole('button', { name: 'Lauf ansehen' }).click();
  await page.locator('.lauf-sheet').waitFor();
  ok(await main.getAttribute('aria-label') === 'Markieren', 'laeufe: on its page the way leads back to marking');
  await main.click();
  await page.waitForTimeout(400);
  ok(await page.locator('.bench').isVisible() && await page.locator('.page').count() === 0, 'laeufe: and there it is');
  ok(errors.length === 0, `laeufe: no errors: ${errors.join(' | ')}`);
  await context.close();
}

// 18. diagnostics (FEATURES.md P1, as v5): from the settings; what is wrong in words first; the parts (engine, sync, network, map, marking)
//     with timings and counters; the log with filters and the previous session; a report to copy that holds no places, names or ids;
//     diagnose mode shows a readout on the map.
{
  const { context, page, errors } = await open(390, 844, 'Mitglied');
  await context.grantPermissions(['clipboard-read', 'clipboard-write']);
  await page.getByRole('button', { name: 'Markieren' }).tap();
  await page.locator('.marker-card').getByRole('button', { name: /^Nordstadt/ }).tap();
  await page.locator('.marker-card').getByRole('button', { name: /^Ohne Lauf/ }).tap();
  await page.waitForSelector('.bench');
  await page.waitForFunction(() => ['houses', 'dots'].some((s) => window.__field.all(s).length > 0), null, { timeout: 15000 });
  await page.waitForTimeout(600);
  // a few taps to mark, and a fault from outside with a name and a place in its text
  for (const [x, y] of [[120, 420], [200, 460], [260, 380]]) { await page.mouse.click(x, y); await page.waitForTimeout(150); }
  await page.evaluate(() => setTimeout(() => { throw new Error('Kim Albrecht at 51.20134, 13.00612 https://x.example/a?b=c'); }));
  await page.waitForTimeout(300);
  // done marking, by the menu: the search would open every Gebiet to look for addresses, and the engine has to say it opened the one
  await page.getByRole('button', { name: 'Fertig' }).click();
  await tile(page, 'Einstellungen');
  await page.getByRole('button', { name: 'Diagnose' }).click();
  await page.locator('.diag').waitFor();
  const tab = async (name) => { await page.locator('.diag-tabs').getByRole('tab', { name }).click(); await page.waitForTimeout(250); };
  const finding = await page.locator('.diag-finding').first().textContent();
  ok(/unerwartete Fehler/.test(finding), `diag: what is wrong comes first, in words (${finding})`);
  ok(await page.locator('.diag-table', { hasText: 'Gerät' }).count() === 1, 'diag: the device');
  await tab('Engine');
  ok(/engine\.ground_ms/.test(await page.locator('.diag').textContent()) && /Gebiete mit Häusern1/.test(await page.locator('.diag').textContent()), 'diag: the street engine, with how long opening a Gebiet took');
  await tab('Sync');
  ok(/Verbundenja/.test(await page.locator('.diag').textContent()) && /sync\.send/.test(await page.locator('.diag').textContent()), 'diag: sync, what it holds and what it sent');
  await tab('Markieren');
  const marking = await page.locator('.diag').textContent();
  ok(/marking\.apply_ms/.test(marking) && /mark\.tap/.test(marking), 'diag: marking, how long to the colour, the last steps');
  await tab('Karte');
  await page.waitForTimeout(1600);
  const map = await page.locator('.diag').textContent();
  const tiles = Number((/Kacheln geladen(\d+)/.exec(map) || [])[1] || 0);
  ok(/Bilder pro Sekunde/.test(map) && /Ebenen\d+/.test(map) && tiles > 0, `diag: the map, frames per second and what it holds (${tiles} tiles)`);
  await tab('Log');
  const lines = await page.locator('.diag-line').count();
  ok(lines >= 3 && await page.locator('.diag-line', { hasText: 'Gebiet geöffnet' }).count() >= 1, `diag: the log (${lines} lines)`);
  await page.locator('.diag').getByRole('button', { name: 'Fehler', exact: true }).click();
  ok(await page.locator('.diag-line.error').count() >= 1 && await page.locator('.diag-line:not(.error)').count() === 0, 'diag: the log by level');
  await page.waitForTimeout(1300);
  ok(await page.locator('.diag-line:not(.error)').count() === 0, 'diag: and it stays filtered while the panel looks again');
  // the report: copied, and nothing in it names a person or a place
  await tab('Status');
  await page.getByRole('button', { name: 'Bericht kopieren' }).click();
  await page.waitForTimeout(400);
  const report = await page.evaluate(() => navigator.clipboard.readText());
  const parsed = JSON.parse(report);
  ok(parsed.schema === 1 && parsed.histograms['marking.apply_ms'] && parsed.probes.sync, 'diag: the report holds the timings and the parts');
  ok(parsed.histograms['map.tap_ms']?.count >= 1, `diag: from a tap to the colour on the screen (${JSON.stringify(parsed.histograms['map.tap_ms'])})`);
  ok(!/Kim|Albrecht|51\.2013|13\.0061|example|nordstadt/i.test(report), 'diag: the report names no person, place, address or id');
  // what this page ended with is there after a reload: the first part was written, on the second try (the browser had closed the
  // connection), the last line only set aside
  const putAway = () => page.evaluate(() => dispatchEvent(new Event('pagehide')));
  await page.evaluate(() => { const t = IDBDatabase.prototype.transaction; IDBDatabase.prototype.transaction = function (...a) { IDBDatabase.prototype.transaction = t; this.close(); return t.apply(this, a); }; });
  await putAway();
  await page.waitForTimeout(300);
  ok(/"code":"page\.error"/.test(await page.evaluate(() => localStorage.getItem('fm-diag-tail'))), 'diag: what could not be written stays set aside');
  await putAway();
  await page.waitForFunction(() => localStorage.getItem('fm-diag-tail') === '');
  await page.evaluate(() => dispatchEvent(new Event('online')));
  await page.reload();
  await page.waitForSelector('#splash', { state: 'detached' });
  await page.getByText('Mitglied', { exact: true }).first().click();
  await page.waitForFunction(() => window.__fmMap && document.querySelector('.map canvas'));
  await tile(page, 'Einstellungen');
  await page.getByRole('button', { name: 'Diagnose' }).click();
  await page.waitForTimeout(400);
  await page.getByRole('button', { name: 'Bericht kopieren' }).click();
  await page.waitForTimeout(400);
  const ended = JSON.parse(await page.evaluate(() => navigator.clipboard.readText())).previous_session;
  ok(ended.filter((e) => e.code === 'page.error').length === 1, `diag: a report after the reload has the fault of before (${ended.length} lines)`);
  await tab('Log');
  await page.locator('.diag').getByRole('button', { name: 'Vorherige Sitzung' }).click();
  await page.locator('.diag-line', { hasText: 'Gebiet geöffnet' }).first().waitFor();
  ok(await page.locator('.diag-line.error').count() === 1 && await page.locator('.diag-line', { hasText: 'Netz wieder da' }).count() === 1, 'diag: the previous session is there whole, its fault once');
  // put away: what is new goes to the device, with what the page before could only set aside
  await putAway();
  await page.waitForFunction(() => localStorage.getItem('fm-diag-tail') === '');
  const kept = await page.evaluate(() => new Promise((done) => {
    indexedDB.open('fm7').onsuccess = (e) => {
      const s = e.target.result.transaction('kept').objectStore('kept');
      const range = IDBKeyRange.bound('log/', 'log0');
      const [keys, texts] = [s.getAllKeys(range), s.getAll(range)];
      s.transaction.oncomplete = () => { e.target.result.close(); done({ keys: keys.result, text: texts.result.join('') }); };
    };
  }));
  ok(kept.keys.length >= 1 && /"step":"mark\.tap"/.test(kept.text), `diag: the device keeps the log, with the steps (${kept.keys.join(', ')})`);
  ok(!/Kim|Albrecht|51\.2013|13\.0061|example|nordstadt/i.test(kept.text), 'diag: and it names no person, place, address or id either');
  ok(errors.length <= 1, `diag: no other errors: ${errors.join(' | ')}`);
  await context.close();
  // diagnose mode: the readout on the map
  const d = await browser.newContext({ viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true });
  const p2 = await d.newPage();
  await p2.goto(base + '?debug&diag=1');
  await p2.waitForSelector('#splash', { state: 'detached' });
  await p2.getByText('Mitglied', { exact: true }).first().click();
  await p2.locator('.diag-readout').waitFor();
  await p2.waitForTimeout(1500);
  ok(/\d+ fps · sync/.test(await p2.locator('.diag-readout').textContent()), `diag: diagnose mode shows a readout (${await p2.locator('.diag-readout').textContent()})`);
  // what a phone tells about the map: frames only while it moves, and nothing fed to it while nobody touches it
  await p2.keyboard.press('Escape');
  await p2.waitForFunction(() => !window.__fmMap.isMoving());
  const told = () => p2.evaluate(() => { const r = JSON.parse(window.__fmDiag()); return { frames: r.histograms['map.moving_ms']?.count ?? 0, fed: r.counters['map.fed'] }; });
  const before = await told();
  await p2.waitForTimeout(1500);
  const still = await told();
  ok(before.fed > 0 && still.fed === before.fed && still.frames === before.frames, `diag: a map at rest is not fed and counts no frames (${JSON.stringify([before, still])})`);
  await p2.evaluate(() => new Promise((done) => { window.__fmMap.once('moveend', done); window.__fmMap.panBy([120, 80], { duration: 600 }); }));
  const moved = await told();
  ok(moved.frames > still.frames && moved.fed === still.fed, `diag: the frames of a moving map, which is fed nothing new (${JSON.stringify(moved)})`);
  await d.close();
}

// 19. settings as v5 (FEATURES.md P1): an accent colour (also one's own) that the app takes on and keeps; the screen stays on while marking.
{
  const { context, page, errors } = await open(390, 844, 'Mitglied');
  // count what is asked of the screen
  await page.evaluate(() => {
    window.__wake = 0;
    navigator.wakeLock.request = async () => { window.__wake++; const l = new EventTarget(); l.release = async () => {}; return l; };
  });
  const primary = () => page.evaluate(() => getComputedStyle(document.documentElement).getPropertyValue('--primary').trim());
  const green = await primary();
  await tile(page, 'Einstellungen');
  await page.getByRole('radio', { name: 'Blau' }).click();
  await page.waitForTimeout(200);
  const blue = await page.evaluate(() => { const d = document.createElement('div'); d.style.color = 'var(--primary)'; document.body.append(d); const c = getComputedStyle(d).color; d.remove(); return c; });
  ok(await primary() !== green && /rgb\(\d+, \d+, (\d+)\)/.exec(blue) && Number(/rgb\((\d+), (\d+), (\d+)\)/.exec(blue)[3]) > Number(/rgb\((\d+), (\d+), (\d+)\)/.exec(blue)[1]), `settings: an accent colour (${blue})`);
  ok(await page.getByRole('radio', { name: 'Blau' }).getAttribute('aria-checked') === 'true', 'settings: the chosen colour is marked');
  ok(await page.getByRole('region', { name: 'Konto' }).isVisible() && await page.getByRole('button', { name: 'Aktion', exact: true }).count() === 0, 'settings: the way to the Aktion only for who runs it');
  await page.locator('.accent-swatch.own input').evaluate((el) => { el.value = '#ff0000'; el.dispatchEvent(new Event('input', { bubbles: true })); });
  await page.waitForTimeout(200);
  ok(await page.evaluate(() => document.documentElement.style.getPropertyValue('--ah')) === '0' && await page.locator('.accent-swatch.own').getAttribute('aria-checked') === 'true', 'settings: a colour of one\'s own');
  await page.reload();
  await page.waitForSelector('#splash', { state: 'detached' });
  ok(await page.evaluate(() => document.documentElement.hasAttribute('data-accent') && document.documentElement.style.getPropertyValue('--ah') === '0'), 'settings: kept on the device');
  await page.evaluate(() => { localStorage.removeItem('fm-accent'); });
  // the screen: asked to stay on when marking starts
  await page.getByText('Mitglied', { exact: true }).first().click();
  await page.waitForFunction(() => window.__fmMap);
  await page.evaluate(() => {
    window.__wake = 0;
    navigator.wakeLock.request = async () => { window.__wake++; const l = new EventTarget(); l.release = async () => {}; return l; };
  });
  await page.getByRole('button', { name: 'Markieren' }).tap();
  await page.locator('.marker-card').getByRole('button', { name: /^Nordstadt/ }).tap();
  await page.locator('.marker-card').getByRole('button', { name: /^Ohne Lauf/ }).tap();
  await page.waitForSelector('.bench');
  await page.waitForTimeout(400);
  ok(await page.evaluate(() => window.__wake) >= 1, 'settings: the screen stays on while marking');
  ok(errors.length === 0, `settings: no errors: ${errors.join(' | ')}`);
  await context.close();
}

// 19b. correcting an ended Lauf (FEATURES.md W7b): the Leitung gives it a name, takes it back (its houses are as before), lets it count again, and
//      deletes it with what was marked in it.
{
  const { context, page, errors } = await open(390, 844, 'Leitung der Aktion');
  const place = async (label) => { await tile(page, label); await page.waitForSelector('.page'); };
  const ended = page.locator('ul[aria-label="Beendet"]');
  const row = ended.locator('.list-item', { hasText: 'Südviertel' }).first();
  const page2 = page.locator('.page').last();
  await place('Läufe');
  const houses = Number((await row.textContent()).match(/(\d+) (Haus|Häuser)$/)[1]);
  const before = await ended.locator('.list-item').count();
  await row.click();
  await page.getByRole('button', { name: 'Lauf bearbeiten' }).click();
  await page.getByLabel('Name').fill('Samstagsrunde');
  await page.getByRole('switch', { name: /Zählt mit/ }).click();
  ok(await page.getByRole('switch', { name: /Zählt nicht mit/ }).waitFor({ timeout: 3000 }).then(() => true, () => false), 'lauf edit: taken back');
  await page.getByRole('button', { name: 'Speichern' }).click();
  const gone = await page.locator('.lauf-sheet .list-item', { hasText: 'Zählt nicht mit' }).waitFor({ timeout: 8000 }).then(() => true, () => false);
  ok(gone && houses > 0 && /Samstagsrunde/.test(await page2.locator('h2').textContent()) && /Südviertel/.test(await page.locator('.lauf-sheet .body').first().textContent()) && await page.locator('.lauf-sheet .stat', { hasText: 'Häuser' }).count() === 0, `lauf edit: its page has the name and no house (of ${houses})`);
  await shot(page, 'lauf-zurueck');
  // the timeline of the Gebiet has a grey point for it
  await home(page);
  await page.locator('.top .searchbar input').click();
  await page.locator('.top .searchbar input').fill('Fortschritt');
  await page.locator('.hits .list-item', { hasText: 'Fortschritt' }).first().click();
  await page.locator('.bilanz .list-item', { hasText: 'Südviertel' }).click();
  const point = page.locator('.zeit', { hasText: 'Samstagsrunde' });
  await point.waitFor();
  const grounds = await page.locator('.zeit:not(.klein) .zeit-punkt').evaluateAll((all) => all.map((e) => [e.classList.contains('zurueck'), getComputedStyle(e).backgroundColor]));
  const back1 = grounds.filter(([is]) => is); const others = grounds.filter(([is]) => !is);
  ok(back1.length === 1 && others.length > 0 && others.every(([, c]) => c !== back1[0][1]) && /zählt nicht mit/.test(await point.textContent()) && await point.locator('.zeit-plus').count() === 0, `lauf edit: its timeline tells of it with a point of another colour and no share (${JSON.stringify(grounds)})`);
  await shot(page, 'verlauf-zurueck');
  await home(page);
  await place('Läufe');
  await ended.locator('.list-item', { hasText: 'Samstagsrunde' }).click();
  await page.getByRole('button', { name: 'Lauf bearbeiten' }).click();
  await page.getByRole('switch').click();
  await page.getByRole('button', { name: 'Speichern' }).click();
  ok(await page.waitForFunction((n) => document.querySelector('.lauf-sheet .stat-n')?.textContent === String(n), houses, { timeout: 8000 }).then(() => true, () => false), 'lauf edit: it counts again, with every house');
  await page.getByRole('button', { name: 'Lauf bearbeiten' }).click();
  await page.getByLabel('Name').fill('Abendrunde');
  await page.getByRole('button', { name: 'Lauf löschen' }).click();
  await page.locator('.page-back').last().click();
  ok(await page.getByLabel('Name').inputValue() === 'Abendrunde', 'lauf edit: what was typed is still there on the way back from deleting');
  await page.locator('.page-back').last().click();
  await page.getByRole('button', { name: 'Lauf bearbeiten' }).click();
  ok(await page.getByLabel('Name').inputValue() === 'Samstagsrunde', 'lauf edit: and given up with the page');
  await page.getByRole('button', { name: 'Lauf löschen' }).click();
  await page.getByRole('radio', { name: /Häuser zurücknehmen/ }).click();
  await page.getByRole('button', { name: 'Endgültig löschen' }).click();
  // (looked at all the while: it does not come back for a moment)
  let back = 0;
  for (let n = 0; n < 30; n++, await page.waitForTimeout(100)) back += await ended.getByText('Samstagsrunde').count();
  ok(back === 0 && await ended.isVisible() && await ended.locator('.list-item').count() === before - 1 && await ended.getByText('Samstagsrunde').count() === 0, 'lauf edit: deleted, and back in the list');
  ok(await page.locator('.snackbar.open').count() === 0, 'lauf edit: nothing was refused');
  ok(errors.length === 0, `lauf edit: no errors: ${errors.join(' | ')}`);
  await context.close();
}

// 20. Gruppen (FEATURES.md P2, U7, as v5): a Gruppe's heading on the page of the Gebiete opens its page, with a way to each part: name and colour (also one
//     of one's own), its Gebiete (a tap hands one over or takes it back), what Members may do (W7), its link, its people; delete once it holds none.
{
  const { context, page, errors } = await open(390, 844, 'Leitung der Aktion');
  const gebiete = async () => {
    await tile(page, 'Gebiete');
    await page.waitForSelector('.page');
  };
  await gebiete();
  await page.locator('.page .heading-btn', { hasText: 'Gruppe Nord' }).click();
  await page.locator('.gruppe-sheet').waitFor();
  ok(/Gruppe Nord/.test(await page.locator(':is(.sheet.open, .shell ~ .page) h2').first().textContent()), 'gruppe: its heading opens its window');
  const part = async (name) => { await page.locator('.gruppe-sheet .list-item', { hasText: name }).click(); await page.waitForTimeout(400); };
  const back = async () => { await page.locator('.page-back').last().click(); await page.waitForTimeout(400); };
  const says = (name) => page.locator('.gruppe-sheet .list-item', { hasText: name }).textContent();
  // its name and its colour (also one of one's own) are kept together
  const edit = async () => { await page.getByRole('button', { name: 'Gruppe bearbeiten' }).click(); await page.locator('.color-pick').first().waitFor(); };
  await edit();
  await page.locator('.gruppe-sheet').getByLabel('Name').fill('Nordost');
  await page.locator('.color-pick').nth(4).click();
  await page.getByRole('button', { name: 'Speichern' }).click();
  await page.waitForTimeout(500);
  ok(/Gruppe Nordost/.test(await page.locator(':is(.sheet.open, .shell ~ .page) h2').first().textContent()), 'gruppe: renamed');
  await edit();
  ok(await page.locator('.color-pick').nth(4).getAttribute('aria-checked') === 'true', 'gruppe: a colour');
  await page.locator('.gruppe-sheet .own-color input').evaluate((el) => { el.value = '#00ff00'; el.dispatchEvent(new Event('change', { bubbles: true })); });
  await page.getByRole('button', { name: 'Speichern' }).click();
  await page.waitForTimeout(500);
  await edit();
  ok(await page.locator('.gruppe-sheet .own-color.chosen').count() === 1 && await page.locator('.gruppe-sheet .color-pick[aria-checked="true"]').count() === 0, 'gruppe: a colour of one\'s own');
  await page.locator('.gruppe-sheet').getByLabel('Name').fill('Probe Ost');
  await page.locator('.color-pick').nth(6).click();
  await page.getByRole('button', { name: 'Gruppe löschen' }).click();
  ok(await page.getByRole('button', { name: 'Endgültig löschen' }).isDisabled() && /noch 2 Gebiete/.test(await says('Gebiete')), 'gruppe: not deleted while it holds Gebiete, and it says so');
  await back();
  ok(await page.locator('.gruppe-sheet').getByLabel('Name').inputValue() === 'Probe Ost' && await page.locator('.color-pick').nth(6).getAttribute('aria-checked') === 'true', 'gruppe: name and colour not yet saved are still there on the way back');
  await back();
  // its Gebiete: one of another Gruppe is handed over, and taken back
  await part('Gebiete');
  const sued = page.locator('.gruppe-sheet .pick-row', { hasText: 'Südviertel' });
  ok(/Gruppe Süd/.test(await sued.textContent()) && await sued.getAttribute('aria-checked') === 'false', 'gruppe: every Gebiet is listed, with its Gruppe now');
  await sued.click();
  await page.waitForTimeout(500);
  ok(await sued.getAttribute('aria-checked') === 'true', 'gruppe: a Gebiet handed to it');
  await sued.click();
  await page.waitForTimeout(500);
  ok(/keine Gruppe/.test(await sued.textContent()), 'gruppe: and taken back (then it has none)');
  await back();
  // what its Members may do: a switch each
  ok(/5 von 6 an/.test(await says('Mitglieder dürfen')), 'gruppe: what Members may do as it is at first');
  await part('Mitglieder dürfen');
  const mark = page.getByRole('switch', { name: 'Häuser markieren' });
  await mark.click();
  await page.waitForTimeout(400);
  ok(await page.getByRole('switch').count() === 6 && await mark.getAttribute('aria-checked') === 'false', 'gruppe: one of them switched off');
  await back();
  ok(/4 von 6 an/.test(await says('Mitglieder dürfen')), 'gruppe: and the others are as they were');
  // its people: one is removed
  const people = Number((await says('Personen')).match(/(\d+) Person/)[1]);
  await part('Personen');
  await page.locator('ul[aria-label="Personen"] .list-item', { hasText: 'Mio Demir' }).click();
  await page.getByRole('button', { name: 'Person entfernen' }).click();
  ok(/Mio Demir.*endet sofort/.test(await page.locator('.shell ~ .page .stack, .page .stack').last().textContent()), 'gruppe: before somebody goes it says what that means');
  await page.locator('.acts').last().getByRole('button', { name: 'Person entfernen' }).click();
  await page.waitForTimeout(500);
  ok(await page.locator('ul[aria-label="Personen"] .list-item', { hasText: 'Mio Demir' }).count() === 0, 'gruppe: somebody removed is not listed any more');
  await back();
  ok(new RegExp(`${people - 1} Person`).test(await says('Personen')), 'gruppe: and not counted');
  // its link: made, renewed (another code), and with it everybody out
  await part('Gruppenlink');
  await page.getByRole('button', { name: 'Link erstellen' }).click();
  const code = async () => (await page.locator('.invite-code').textContent()).trim();
  const first = await code();
  await page.getByRole('button', { name: 'Link erneuern' }).click();
  await page.getByRole('switch', { name: /Alle treten neu bei/ }).click();
  // on the narrowest phone with large letters what follows from it is read to its end
  await page.setViewportSize({ width: 320, height: 844 });
  await page.evaluate(() => { document.documentElement.style.fontSize = '22px'; });
  const cut = await page.locator('.list.full :is(.list-headline, .list-support)').evaluateAll((all) => all.filter((e) => e.scrollWidth > e.clientWidth).map((e) => e.textContent));
  ok(cut.length === 0 && await page.locator('.list.full .list-headline').count() === 2, `gruppe: what renewing does is not cut off (${cut.join(' | ')})`);
  await page.evaluate(() => { document.documentElement.style.fontSize = ''; });
  await page.setViewportSize({ width: 390, height: 844 });
  await page.locator('.acts').last().getByRole('button', { name: 'Link erneuern' }).click();
  await page.waitForFunction((was) => { const now = document.querySelector('.invite-code')?.textContent.trim(); return now && now !== was; }, first, { timeout: 4000 }).catch(() => {});
  ok(/^[A-Z0-9]{5}-[A-Z0-9]{5}$/.test(await code()) && await code() !== first, 'gruppe: a renewed link has another code');
  await back();
  ok(/^\D*1 Person\b/.test(await says('Personen')), 'gruppe: whoever does not lead has to join again');
  await back();
  // a new one: made, then deleted
  await page.locator('.page').getByRole('button', { name: 'Neue Gruppe' }).click();
  await page.locator('.dialog.open input:not([type="color"])').fill('Probe');
  await page.locator('.dialog.open .color-pick').nth(2).click();
  await page.locator('.dialog.open').getByRole('button', { name: 'Anlegen' }).click();
  await page.waitForTimeout(500);
  await page.locator('.page .heading-btn', { hasText: 'Gruppe Probe' }).click();
  await page.getByRole('button', { name: 'Gruppe bearbeiten' }).click();
  await page.getByRole('button', { name: 'Gruppe löschen' }).click();
  await page.getByRole('button', { name: 'Endgültig löschen' }).click();
  await page.waitForTimeout(600);
  ok(await page.locator('.page .heading-btn').count() > 0 && await page.locator('.page .heading-btn', { hasText: 'Gruppe Probe' }).count() === 0, 'gruppe: deleted, and back in the list');
  ok(errors.length === 0, `gruppe: no errors: ${errors.join(' | ')}`);
  await context.close();
}
{
  // who leads the Gruppe and may not draw is offered no Gebiet to hand over: only those it has are listed
  const { context, page, errors } = await open(390, 844, 'Gruppenleitung');
  await tile(page, 'Gebiete');
  await page.locator('.page .heading-btn', { hasText: 'Gruppe Nord' }).click();
  await page.locator('.gruppe-sheet .list-item', { hasText: 'Gebiete' }).click();
  await page.waitForTimeout(400);
  ok(await page.locator('.gruppe-sheet .list-item').count() > 0 && await page.locator('.gruppe-sheet').getByRole('checkbox').count() === 0, 'gruppe: its lead sees its Gebiete, and nothing to tick');
  ok(errors.length === 0, `gruppe lead: no errors: ${errors.join(' | ')}`);
  await context.close();
}

// 21. managing a Gebiet (FEATURES.md P4, U7, as v5): from its sheet, a list: rename, its Gruppe (chosen from a list), a new outline (its
//     corners go into the drawing, it can be drawn anew, "Fertig" saves it and its houses are found again), delete.
{
  const { context, page, errors } = await open(390, 844, 'Leitung der Aktion');
  const sheetOf = async (name) => {
    await tile(page, 'Gebiete');
    await page.waitForSelector('.page');
    await page.locator('.page .list-item', { hasText: name }).first().click();
    await page.locator('.gebiet-sheet').waitFor();
  };
  await sheetOf('Nordstadt');
  // B12: the wave of how far stands still and ends on the middle line: its length is whole half waves (1.25rem)
  const wave = await page.evaluate(() => {
    const bar = document.querySelector('.gebiet-sheet .progress');
    // at 37 % (the Gebiet of the try-out may be at 0 %, where the bar is a flat line)
    bar.classList.remove('flat');
    bar.style.setProperty('--value', '37');
    const done = bar.querySelector('.progress-done');
    done.style.transition = 'none';
    const half = 1.25 * parseFloat(getComputedStyle(document.documentElement).fontSize);
    const w = done.getBoundingClientRect().width;
    return { w, half, whole: bar.getBoundingClientRect().width, still: getComputedStyle(done).animationName };
  });
  const rest = wave.w % wave.half;
  ok(wave.still === 'none', `gebiet: the wave stands still (${wave.still})`);
  ok((rest < 0.5 || wave.half - rest < 0.5) && wave.w <= wave.whole * 0.37 + 0.5 && wave.w > wave.whole * 0.37 - wave.half,
    `gebiet: the wave ends on the middle line (${wave.w.toFixed(1)} px of ${wave.whole.toFixed(0)} at 37 %)`);
  const manage = page.locator(':is(.sheet.open, .shell ~ .page) ul[aria-label="Verwalten"]');
  ok((await manage.locator('.list-headline').allTextContents()).join('|') === 'Umbenennen|Gruppe|Umriss bearbeiten|Löschen', 'gebiet: what can be done, as a list');
  await manage.getByRole('button', { name: /^Gruppe/ }).click();
  await page.locator('.dialog.open ul[aria-label="Gruppe"]').getByRole('radio', { name: 'Süd' }).click();
  await page.waitForTimeout(500);
  ok(/Süd/.test(await manage.getByRole('button', { name: /^Gruppe/ }).textContent()), 'gebiet: handed to another Gruppe, from a list');
  await manage.getByRole('button', { name: 'Umbenennen' }).click();
  // the window stays while the others of the try-out mark (the sheet is drawn anew with every mark; its windows must not be)
  await page.waitForTimeout(3000);
  ok(await page.locator('.dialog.open input').count() === 1, 'gebiet: a window stays open while others mark');
  await page.locator('.dialog.open input').fill('Nordstadt Mitte');
  await page.locator('.dialog.open').getByRole('button', { name: 'Speichern' }).click();
  await page.waitForTimeout(500);
  ok(/Nordstadt Mitte/.test(await page.locator(':is(.sheet.open, .shell ~ .page) h2').first().textContent()), 'gebiet: renamed');
  // a new outline: the corners come into the drawing, the last one goes, "Fertig" saves
  const ringOf = () => page.evaluate(() => window.__fmMap.querySourceFeatures('fm-areas').find((f) => f.properties.key === 'nordstadt')?.geometry.coordinates[0].length ?? 0);
  const before = await ringOf();
  await manage.getByRole('button', { name: 'Umriss bearbeiten' }).click();
  await page.waitForSelector('.bench .bench-count');
  const corners = Number((await page.locator('.bench-count').textContent()).replace(/\D/g, ''));
  ok(corners === before - 1 && corners >= 4, `gebiet: its corners come into the drawing (${corners} of a ring of ${before})`);
  // the corners it came with are no steps back; one set to them is, then the old outline is kept
  const depth = async (n) => page.waitForFunction((n) => history.state === n, n, { timeout: 2000 }).then(() => true, () => false);
  const count = async () => Number((await page.locator('.bench-count').textContent()).replace(/\D/g, ''));
  const [came, from] = [await count(), await page.evaluate(() => history.state)];
  const spot = await page.evaluate(() => { const c = window.__fmMap.getCanvas().getBoundingClientRect(); return [c.x + c.width / 2, c.y + c.height / 2]; });
  await page.mouse.click(...spot);
  ok(await depth(from + 1) && await count() === came + 1, `gebiet: a corner more is a step back (${from}, ${came})`);
  await page.goBack({ waitUntil: 'commit' }).catch(() => {});
  ok(await depth(from) && await count() === came, 'gebiet: the way back takes it, the outline is as it came');
  // drawn anew: a smaller square inside the old outline
  await page.getByRole('button', { name: 'Neu zeichnen' }).click();
  const box = await page.evaluate(() => {
    const m = window.__fmMap; const c = m.getCanvas().getBoundingClientRect();
    const xs = m.querySourceFeatures('fm-areas').find((f) => f.properties.key === 'nordstadt').geometry.coordinates[0].map((p) => m.project(p));
    const cx = xs.reduce((a, p) => a + p.x, 0) / xs.length, cy = xs.reduce((a, p) => a + p.y, 0) / xs.length;
    const r = Math.min(...xs.map((p) => Math.abs(p.x - cx))) * 0.4;
    return [[cx - r, cy - r], [cx + r, cy - r], [cx + r, cy + r], [cx - r, cy + r]].map(([x, y]) => [c.x + x, c.y + y]);
  });
  for (const [x, y] of box) { await page.mouse.click(x, y); await page.waitForTimeout(150); }
  ok(Number((await page.locator('.bench-count').textContent()).replace(/\D/g, '')) === 4, 'gebiet: drawn anew');
  ok(await depth(from + 4), 'gebiet: and every corner of it is a step back');
  await page.getByRole('button', { name: 'Fertig' }).click();
  const saved = await page.waitForFunction(() => /Umriss gespeichert/.test(document.querySelector('.note.open, .bench-flash')?.textContent ?? ''), null, { timeout: 15000 }).then(() => true, () => false);
  await page.waitForTimeout(500);
  ok(saved && await ringOf() === 5 && await page.locator('.bench').count() === 0, `gebiet: the new outline is saved and its houses found again (${await ringOf()} points)`);
  ok(errors.length === 0, `gebiet: no errors: ${errors.join(' | ')}`);
  await context.close();
}

// 22. hints and notes (FEATURES.md P8, as v5): on a house as a list of switches and a note; the house gets a ring on the map; all of a Gebiet
//     in one window, by kind, a tap shows the house; "Nochmal" is a task that is ticked off; a note on the whole Gebiet.
{
  const { context, page, errors } = await open(390, 844, 'Mitglied');
  await page.getByRole('button', { name: 'Markieren' }).tap();
  await page.locator('.marker-card').getByRole('button', { name: /^Nordstadt/ }).tap();
  await page.locator('.marker-card').getByRole('button', { name: /^Ohne Lauf/ }).tap();
  await page.waitForSelector('.bench');
  await page.waitForFunction(() => ['houses', 'dots'].some((s) => window.__field.all(s).length > 0), null, { timeout: 15000 });
  await page.evaluate(() => window.__fmMap.jumpTo({ zoom: 17.5 }));
  await page.waitForTimeout(800);
  await page.keyboard.press('a');
  await page.locator('.bench-tool').tap();
  await page.getByRole('radio', { name: 'Ansehen' }).tap();
  const house = await page.evaluate(() => {
    const m = window.__fmMap; const c = m.getCanvas().getBoundingClientRect();
    const f = m.queryRenderedFeatures({ layers: ['houses-fill'] }).find((f) => { const p = m.project(f.geometry.coordinates[0][0]); return p.x > 60 && p.x < c.width - 60 && p.y > 200 && p.y < c.height - 250; });
    const r = f.geometry.coordinates[0]; const p = m.project([(r[0][0] + r[2][0]) / 2, (r[0][1] + r[2][1]) / 2]);
    return { key: window.__field.key(f.id), x: c.x + p.x, y: c.y + p.y };
  });
  await page.mouse.click(house.x, house.y);
  await page.locator(':is(.sheet.open, .shell ~ .page) ul[aria-label="Hinweise"]').waitFor();
  ok(await page.locator(':is(.sheet.open, .shell ~ .page) ul[aria-label="Hinweise"] [role="checkbox"]').count() === 5, 'notes: the hints of a house as a list of switches');
  await page.locator(':is(.sheet.open, .shell ~ .page) ul[aria-label="Hinweise"]').getByRole('checkbox', { name: /Nochmal/ }).click();
  await page.waitForTimeout(400);
  ok(await page.locator(':is(.sheet.open, .shell ~ .page) ul[aria-label="Hinweise"]').getByRole('checkbox', { name: /Nochmal/ }).getAttribute('aria-checked') === 'true', 'notes: a hint given');
  ok(await page.evaluate((k) => window.__field.state('houses', k).note === true, house.key), 'notes: the house carries a ring on the map');
  await page.keyboard.press('Escape');
  await page.waitForTimeout(300);
  // the window of the Gebiet
  await page.locator('.bench-ring').tap();
  await page.locator('.gebiet-sheet').waitFor();
  await page.locator(':is(.sheet.open, .shell ~ .page) ul[aria-label="Mehr"]').getByRole('button', { name: 'Hinweise' }).click();
  await page.locator('.notes-sheet ul[aria-label="Hinweise"]').waitFor();
  const rows = await page.locator('.notes-sheet ul[aria-label="Hinweise"] .list-item').count();
  ok(rows >= 1 && await page.locator('.notes-sheet .list-item', { hasText: 'Nochmal' }).count() >= 1, `notes: all of the Gebiet in one window (${rows})`);
  await page.locator('.notes-sheet select').selectOption('info');
  await page.waitForTimeout(300);
  ok(await page.locator('.notes-sheet .list-item', { hasText: 'Nochmal' }).count() === 0, 'notes: by kind');
  await page.locator('.notes-sheet select').selectOption('');
  await page.locator('.notes-sheet input').fill('Hof hinten über das Tor');
  await page.locator('.notes-sheet').getByRole('button', { name: 'Speichern' }).click();
  await page.waitForTimeout(400);
  ok(await page.locator('.notes-sheet .list-item', { hasText: 'Hof hinten' }).count() === 1 && /ganzes Gebiet/.test(await page.locator('.notes-sheet .list-item', { hasText: 'Hof hinten' }).textContent()), 'notes: a note on the whole Gebiet');
  // out of the Gebiet, the way over the list: a house is looked at on the map, so the list steps aside, and is there again after it
  await page.evaluate(() => window.__fmMap.jumpTo({ zoom: 17.5 }));
  for (let i = 0; i < 3; i++) { await page.keyboard.press('Escape'); await page.waitForTimeout(250); }
  await page.locator('.bench').getByRole('button', { name: /^Fertig/ }).first().tap();
  await page.locator('.bench').waitFor({ state: 'detached' });
  await tile(page, 'Gebiete');
  await page.locator('.page .list-item', { hasText: 'Nordstadt' }).click();
  await page.locator('.gebiet-sheet').getByRole('button', { name: 'Hinweise' }).click();
  await page.locator('.notes-sheet .list-item').filter({ hasNotText: 'ganzes Gebiet' }).first().locator('.note-open').click();
  await page.locator('.sheet.open').waitFor();
  await page.waitForTimeout(700);
  const over = await page.evaluate(() => { const top = document.querySelector('.sheet.open').getBoundingClientRect().top; const el = document.elementFromPoint(150, top - 12); return el.closest('.map') ? 'map' : `${el.className || el.tagName} at ${Math.round(top)}`; });
  ok(over === 'map' && !await page.locator('.under .page').isVisible(), `notes: over the sheet of a house is the map, not the list that led to it (${over})`);
  await page.keyboard.press('Escape');
  await page.waitForTimeout(400);
  ok(await page.locator('.notes-sheet').count() === 1, 'notes: one step back are the notes');
  const before = await page.locator('.notes-sheet .list-item', { hasText: 'Nochmal' }).count();
  await page.locator('.notes-sheet .list-item', { hasText: 'Nochmal' }).first().getByRole('button', { name: 'Erledigt' }).click();
  await page.waitForTimeout(400);
  ok(await page.locator('.notes-sheet .list-item', { hasText: 'Nochmal' }).count() === before - 1, '"Nochmal" is a task, ticked off');
  ok(errors.length === 0, `notes: no errors: ${errors.join(' | ')}`);
  await context.close();
}

// 23. what the team did (FEATURES.md P7, as v5): on the team page, per person how many houses today, and the latest changes.
{
  const { context, page, errors } = await open(390, 844, 'Leitung der Aktion');
  // the others of the try-out mark now and then: wait for some of it
  await page.waitForTimeout(4000);
  await tile(page, 'Team');
  await page.waitForSelector('.page');
  const today = await page.waitForFunction(() => [...document.querySelectorAll('.page .list-support')].some((s) => /^heute \d+ (Haus|Häuser)/.test(s.textContent)), null, { timeout: 15000 }).then(() => true, () => false);
  ok(today, 'team: how many houses each did today');
  const last = await page.locator('.page ul[aria-label="Zuletzt"] .list-item').count();
  ok(last >= 1 && last <= 8, `team: the latest changes (${last})`);
  ok(errors.length === 0, `team: no errors: ${errors.join(' | ')}`);
  await context.close();
}

// 24. Abholen (FEATURES.md P9, as v5): a collecting area lists its parts and offers to draw one (the drawing then is a part of it: no choice of
//     kind); a helper takes a part over, says it is done (every house of it done in one step) and gives it back.
{
  const { context, page, errors } = await open(390, 844, 'Helfer');
  const sheetOf = async (p, name) => {
    await tile(p, 'Gebiete');
    await p.waitForSelector('.page');
    await p.locator('.page .list-item', { hasText: name }).first().click();
    await p.locator('.gebiet-sheet').waitFor();
  };
  await sheetOf(page, 'Ost 1');
  await page.getByRole('button', { name: 'Übernehmen' }).click();
  await page.locator(':is(.sheet.open, .shell ~ .page)').getByRole('button', { name: 'Gebiet erledigt' }).waitFor({ timeout: 5000 });
  ok(true, 'abholen: a helper takes a part over');
  let said = '';
  for (let i = 0; i < 10 && !/Gebiet erledigt ·/.test(said); i++) {
    await page.locator(':is(.sheet.open, .shell ~ .page)').getByRole('button', { name: 'Gebiet erledigt' }).click();
    await page.waitForTimeout(700);
    said = await page.evaluate(() => [...document.querySelectorAll('.note.open, .snackbar.open')].map((n) => n.textContent).join(' '));
  }
  ok(/Gebiet erledigt · \d+/.test(said), `abholen: done, every house of it at once (${said})`);
  const pct = await page.locator('.gebiet-sheet .title.tabular').textContent();
  ok(/100 %/.test(pct), `abholen: the part is done (${pct})`);
  await page.getByRole('button', { name: 'Zurückgeben' }).click();
  await page.waitForTimeout(500);
  ok(await page.getByRole('button', { name: 'Übernehmen' }).count() === 1, 'abholen: and given back');
  ok(errors.length === 0, `abholen: no errors: ${errors.join(' | ')}`);
  await context.close();
  const lead = await open(390, 844, 'Leitung der Aktion');
  await sheetOf(lead.page, 'Sammelbezirk Ost');
  const parts = await lead.page.locator(':is(.sheet.open, .shell ~ .page) ul[aria-label="Teilgebiete"] .list-headline').allTextContents();
  ok(parts.join('|') === 'Ost 1|Ost 2|Teilgebiet zeichnen', `abholen: a collecting area lists its parts (${parts.join('|')})`);
  await lead.page.locator(':is(.sheet.open, .shell ~ .page) ul[aria-label="Teilgebiete"]').getByRole('button', { name: 'Teilgebiet zeichnen' }).click();
  await lead.page.waitForSelector('.bench .bench-count');
  const c = await lead.page.evaluate(() => { const r = document.querySelector('.map').getBoundingClientRect(); return [r.width / 2, r.height / 2]; });
  for (const [dx, dy] of [[-40, -40], [40, -40], [40, 40]]) { await lead.page.mouse.click(c[0] + dx, c[1] + dy); await lead.page.waitForTimeout(150); }
  await lead.page.getByRole('button', { name: 'Fertig' }).click();
  await lead.page.locator(':is(.sheet.open, .shell ~ .page)').waitFor();
  ok(await lead.page.locator(':is(.sheet.open, .shell ~ .page)').getByRole('radio', { name: 'Austeilen' }).count() === 0, 'abholen: a part is drawn as a part of it, no choice of kind');
  await lead.context.close();
}

// 25. Sonder-Marker (FEATURES.md P8, as v5): at a house, set in a window (what is fetched, a hint); a point on the map in the colour of its
//     status; a tap opens its window, the status chosen from a list; in the list of the Gebiet as its own kind; deleted from its window.
{
  const { context, page, errors } = await open(390, 844, 'Mitglied');
  await page.getByRole('button', { name: 'Markieren' }).tap();
  await page.locator('.marker-card').getByRole('button', { name: /^Nordstadt/ }).tap();
  await page.locator('.marker-card').getByRole('button', { name: /^Ohne Lauf/ }).tap();
  await page.waitForSelector('.bench');
  await page.waitForFunction(() => ['houses', 'dots'].some((s) => window.__field.all(s).length > 0), null, { timeout: 15000 });
  await page.evaluate(() => window.__fmMap.jumpTo({ zoom: 17.5 }));
  await page.waitForTimeout(800);
  await page.locator('.bench-tool').tap();
  await page.getByRole('radio', { name: 'Ansehen' }).tap();
  const house = await page.evaluate(() => {
    const m = window.__fmMap; const c = m.getCanvas().getBoundingClientRect();
    const f = m.queryRenderedFeatures({ layers: ['houses-fill'] }).find((f) => { const p = m.project(f.geometry.coordinates[0][0]); return p.x > 60 && p.x < c.width - 60 && p.y > 200 && p.y < c.height - 250; });
    const r = f.geometry.coordinates[0]; const p = m.project([(r[0][0] + r[2][0]) / 2, (r[0][1] + r[2][1]) / 2]);
    return { key: f.properties.key, x: c.x + p.x, y: c.y + p.y };
  });
  await page.mouse.click(house.x, house.y);
  const list = page.locator(':is(.sheet.open, .shell ~ .page) ul[aria-label="Sonder-Marker"]');
  await list.waitFor();
  const add = async (title, hint) => {
    await list.getByRole('button', { name: 'Sonder-Marker setzen' }).click();
    const d = page.locator('.dialog.open');
    await d.locator('input').nth(0).fill(title);
    await d.locator('input').nth(1).fill(hint);
    await d.getByRole('button', { name: 'Setzen' }).click();
    await page.waitForTimeout(400);
  };
  await add('Altpapier', 'Hinterhof');
  const row = list.locator('.list-item', { hasText: 'Altpapier' });
  ok(await row.count() === 1 && /Offen · Hinterhof/.test(await row.textContent()), 'pin: set at a house, open, with its hint');
  ok(await page.locator(':is(.sheet.open, .shell ~ .page) .list-item', { hasText: 'Hinterhof' }).count() === 1, 'pin: its hint is not shown again as a note');
  // a point comes once per tile it lies in: one per Sonder-Marker
  const color = () => page.evaluate(() => [...new Map(window.__fmMap.querySourceFeatures('fm-pins').map((f) => [f.properties.key, f.properties.color])).values()]);
  ok(JSON.stringify(await color()) === '["#c77dff"]', `pin: a point on the map in the colour of open (${JSON.stringify(await color())})`);
  await row.click();
  const status = page.locator('.dialog.open ul[aria-label="Status"]');
  await status.waitFor();
  ok((await status.locator('.list-headline').allTextContents()).join('|') === 'Offen|Erledigt', 'pin: its status chosen from a list');
  await status.getByRole('radio', { name: 'Erledigt' }).click();
  await page.waitForTimeout(400);
  ok(await status.getByRole('radio', { name: 'Erledigt' }).getAttribute('aria-checked') === 'true', 'pin: done');
  await page.locator('.dialog.open').getByRole('button', { name: 'Fertig' }).click();
  await page.waitForTimeout(300);
  ok(/Erledigt/.test(await row.textContent()) && JSON.stringify(await color()) === '["#3ee0b8"]', 'pin: shown so, in the list and on the map');
  // a second one, deleted again from its window
  await add('Kiste', '');
  ok(await list.locator('.list-item', { hasText: 'Kiste' }).count() === 1, 'pin: a second one at the same house');
  await list.locator('.list-item', { hasText: 'Kiste' }).click();
  await page.locator('.dialog.open').getByRole('button', { name: 'Löschen' }).click();
  await page.waitForTimeout(400);
  ok(await list.locator('.list-item', { hasText: 'Kiste' }).count() === 0 && (await color()).length === 1, 'pin: deleted from its window');
  await page.keyboard.press('Escape');
  await page.waitForTimeout(300);
  // in the list of the Gebiet, as its own kind
  await page.locator('.bench-ring').tap();
  await page.locator('.gebiet-sheet').waitFor();
  await page.locator(':is(.sheet.open, .shell ~ .page) ul[aria-label="Mehr"]').getByRole('button', { name: 'Hinweise' }).click();
  await page.locator('.notes-sheet ul[aria-label="Hinweise"]').waitFor();
  await page.locator('.notes-sheet select').selectOption('pin');
  await page.waitForTimeout(300);
  const kinds = await page.locator('.notes-sheet .list-item .list-headline').allTextContents();
  ok(kinds.join('|') === 'Altpapier' && /Erledigt/.test(await page.locator('.notes-sheet .list-item').first().textContent()), `pin: in the list of the Gebiet as its own kind (${kinds.join('|')})`);
  ok(errors.length === 0, `pin: no errors: ${errors.join(' | ')}`);
  await context.close();
}

// 26. Vorlagen (FEATURES.md P11, as v5): who manages the Aktion saves its map as a file and loads one; loading shows the plan as a list first;
//     the same file again plans nothing; a new Gruppe and a new Gebiet from a file are made; a foreign file is refused.
{
  const { context, page, errors } = await open(390, 844, 'Leitung der Aktion');
  await tile(page, 'Aktion');
  const rows = page.getByRole('region', { name: 'Vorlage' });
  await rows.waitFor();
  const [download] = await Promise.all([page.waitForEvent('download'), rows.getByRole('button', { name: 'Als Datei speichern' }).click()]);
  const text = await readFile(await download.path(), 'utf8');
  const t = JSON.parse(text);
  ok(t.format === 'verteil-flyer-action-template' && t.version === 1 && t.areas.length >= 3 && t.teams.length >= 1 && /\.aktion\.json$/.test(download.suggestedFilename()),
    `vorlage: saved as a file (${t.areas.length} Gebiete, ${t.teams.length} Gruppen, ${download.suggestedFilename()})`);
  ok(!/"(marks|notes|houses|by)"/.test(text), 'vorlage: no progress and no people in it');
  const load = async (body) => {
    const [chooser] = await Promise.all([page.waitForEvent('filechooser'), rows.getByRole('button', { name: 'Aus Datei laden' }).click()]);
    await chooser.setFiles({ name: 'v.aktion.json', mimeType: 'application/json', buffer: Buffer.from(body) });
    await page.waitForTimeout(500);
  };
  const plan = async () => Object.fromEntries(await page.locator('.dialog.open ul[aria-label="Plan"] .list-item').evaluateAll((items) =>
    items.map((i) => [i.querySelector('.list-headline').textContent, i.querySelector('.list-support').textContent])));
  await load(text);
  const same = await plan();
  // a window over a sheet stands in the middle of the screen, not in the sheet (the sheet moves with transform)
  const box = await page.locator('.dialog.open').boundingBox();
  ok(Math.abs(box.y + box.height / 2 - 844 / 2) < 24 && Math.abs(box.x - (390 - box.x - box.width)) < 2,
    `vorlage: the window stands in the middle of the screen (${Math.round(box.x)}, ${Math.round(box.y)}, ${Math.round(box.width)} × ${Math.round(box.height)})`);
  ok(same['Neue Gebiete'] === '0' && same['Neuer Umriss'] === '0' && same['Unverändert'] === String(t.areas.length), `vorlage: the same file again plans nothing (${JSON.stringify(same)})`);
  ok(await page.locator('.dialog.open').getByRole('button', { name: 'Übernehmen' }).isDisabled(), 'vorlage: and there is nothing to take over');
  await page.locator('.dialog.open').getByRole('button', { name: 'Abbrechen' }).click();
  // a new Gruppe and a new Gebiet far from the others
  const [x, y] = t.areas[0].ring[0];
  const far = [[x + 0.05, y + 0.05], [x + 0.052, y + 0.05], [x + 0.052, y + 0.052], [x + 0.05, y + 0.052], [x + 0.05, y + 0.05]];
  const more = { ...t, teams: [...t.teams, { name: 'Westgruppe', color: '#2cba3a' }], areas: [...t.areas, { name: 'Neuland', team: 'Westgruppe', ring: far }] };
  await load(JSON.stringify(more));
  const fresh = await plan();
  ok(fresh['Neue Gruppen'] === '1' && fresh['Neue Gebiete'] === '1' && fresh['Unverändert'] === String(t.areas.length), `vorlage: the plan as a list (${JSON.stringify(fresh)})`);
  await page.locator('.dialog.open').getByRole('button', { name: 'Übernehmen' }).click();
  await page.waitForTimeout(800);
  const said = await page.evaluate(() => [...document.querySelectorAll('.note.open, .snackbar.open')].map((n) => n.textContent).join(' '));
  ok(/Vorlage übernommen · 2 Schritte/.test(said), `vorlage: taken over (${said})`);
  await load(JSON.stringify(more));
  const again = await plan();
  ok(again['Neue Gruppen'] === '0' && again['Neue Gebiete'] === '0', `vorlage: and is there now (${JSON.stringify(again)})`);
  await page.locator('.dialog.open').getByRole('button', { name: 'Abbrechen' }).click();
  await load('{"format":"something-else"}');
  const told = await page.evaluate(() => [...document.querySelectorAll('.snackbar.open')].map((n) => n.textContent).join(' '));
  ok(/keine Vorlage/.test(told) && await page.locator('.dialog.open ul[aria-label="Plan"]').count() === 0, `vorlage: a foreign file is refused (${told})`);
  ok(errors.length === 0, `vorlage: no errors: ${errors.join(' | ')}`);
  await context.close();
}

// 3. a viewer: only how far, and done
{
  const { context, page, errors } = await open(390, 844, 'Zuschauen');
  await work(page);
  ok(await page.locator('.bench-paint').count() === 0 && await page.locator('.bench-tool').count() === 0, 'viewer: nothing to set is offered');
  ok(await page.getByRole('button', { name: 'Fertig' }).isVisible(), 'viewer: done is there');
  await shot(page, 'bench-viewer');
  ok(errors.length === 0, `viewer: no errors: ${errors.join(' | ')}`);
  await context.close();
}

// 4. drawing a Gebiet: the same pill, corners counted, done from three
{
  const { context, page, errors } = await open(390, 844, 'Leitung der Aktion');
  await drawNew(page);
  const map = await rect(page, '.map');
  ok(await page.getByRole('button', { name: 'Fertig' }).isDisabled(), 'draw: done waits for three corners');
  for (const [fx, fy] of [[0.2, 0.2], [0.5, 0.18], [0.45, 0.32]]) await page.mouse.click(map.x + map.w * fx, map.y + map.h * fy);
  await page.waitForTimeout(300);
  ok((await page.locator('.bench-count').textContent()).trim() === '3', 'draw: three corners counted');
  ok(await page.getByRole('button', { name: 'Fertig' }).isEnabled(), 'draw: done is offered');
  ok((await rect(page, '.bench')).h <= 56.5, 'draw: one row');
  await shot(page, 'bench-draw');
  await page.getByRole('button', { name: 'Abbrechen' }).click();
  ok(await page.locator('.bench').count() === 0, 'draw: given up');
  // drawn to the end: named, saved, the houses derived on the background thread
  const asked = [];
  page.on('request', (r) => asked.push(new URL(r.url()).pathname));
  await drawNew(page);
  // a free square on the screen, beside every Gebiet the place already has
  const free = await page.evaluate(() => {
    const m = window.__fmMap; const c = m.getCanvas().getBoundingClientRect();
    const boxes = m.querySourceFeatures('fm-areas').map((f) => {
      const xs = f.geometry.coordinates[0].map((p) => m.project(p));
      return [Math.min(...xs.map((p) => p.x)), Math.min(...xs.map((p) => p.y)), Math.max(...xs.map((p) => p.x)), Math.max(...xs.map((p) => p.y))];
    });
    const side = 50;
    for (let y = c.height * 0.25; y < c.height * 0.7; y += 10) for (let x = 20; x < c.width - side - 20; x += 10) {
      if (boxes.every(([a, b, cc, d]) => x + side < a - 8 || x > cc + 8 || y + side < b - 8 || y > d + 8)) return [c.x + x, c.y + y, side];
    }
    return null;
  });
  ok(free !== null, 'draw: a free place on the screen');
  const [fx0, fy0, side] = free;
  for (const [dx, dy] of [[0, 0], [side, 0], [side, side], [0, side]]) await page.mouse.click(fx0 + dx, fy0 + dy);
  await page.getByRole('button', { name: 'Fertig' }).click();
  await page.getByLabel('Name des Gebiets').fill('Probeviertel');
  await page.getByRole('button', { name: 'Speichern' }).click();
  // what went well is said quietly (FEATURES.md U9): working in the new Gebiet, a light word over the bench, never as a message (that is
  // for what went wrong); and no note stands on it
  const said = await page.waitForFunction(() => {
    const t = document.querySelector('.note.open, .bench-flash.quiet')?.textContent ?? '';
    return /Gebiet angelegt( ·|,)/.test(t) ? t : null;
  }, null, { timeout: 30000 }).then((h) => h.jsonValue(), () => '');
  ok(said && await page.locator('.snackbar.open').count() === 0 && await page.locator('.note.open').count() === 0, `draw: it is said quietly, not as a message (${said.trim()})`);
  ok(/Gebiet angelegt · [1-9][\d.]* Häuser/.test(said), `draw: the houses are found (${said.trim()})`);
  ok(asked.includes('/derive-worker.js') && asked.includes('/fm_derive_bg.wasm'), 'draw: derived on the background thread');
  ok(errors.length === 0, `draw: no errors: ${errors.join(' | ')}`);
  await context.close();
}

// 5. where the device is: found and followed, let go by a drag, followed again, hidden; a browser that does not allow it says so
{
  const at = { latitude: 51.2032, longitude: 13.0101, accuracy: 25 };
  const context = await browser.newContext({ viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true, geolocation: at, permissions: ['geolocation'] });
  await context.addInitScript(readField);
  const page = await context.newPage();
  const errors = [];
  page.on('pageerror', (e) => errors.push(String(e)));
  await page.goto(base + '?debug');
  await page.waitForSelector('#splash', { state: 'detached' });
  await page.getByText('Leitung der Aktion', { exact: true }).first().click();
  await page.waitForFunction(() => window.__fmMap && document.querySelector('.map canvas'));
  await page.waitForTimeout(600);
  const away = (a) => page.evaluate(({ latitude, longitude }) => { const c = window.__fmMap.getCenter(); return Math.hypot(c.lng - longitude, c.lat - latitude) * 111320; }, a);
  ok(await away(at) > 100, 'locate: the map starts elsewhere');
  await page.getByRole('button', { name: 'Mein Standort' }).click();
  await page.getByRole('button', { name: 'Standort ausblenden' }).waitFor({ timeout: 10000 });
  await page.waitForTimeout(900);
  ok(await away(at) < 3, 'locate: found, the map puts it in the middle');
  ok(await page.evaluate(() => window.__fmMap.queryRenderedFeatures({ layers: ['me-dot'] }).length === 1 && window.__fmMap.queryRenderedFeatures({ layers: ['me-accuracy'] }).length === 1), 'locate: the dot and its circle are drawn');
  ok(await page.evaluate(() => window.__fmMap.getZoom() >= 16.5), 'locate: close enough to see houses');
  await shot(page, 'locate-follow');
  const map = await rect(page, '.map');
  await page.mouse.move(map.x + map.w / 2, map.y + map.h / 2);
  await page.mouse.down();
  await page.mouse.move(map.x + map.w / 2 - 120, map.y + map.h / 2 + 80, { steps: 8 });
  await page.mouse.up();
  await page.getByRole('button', { name: 'Zum Standort' }).waitFor({ timeout: 5000 });
  ok(await away(at) > 20, 'locate: a drag lets the map go, the dot stays');
  await context.setGeolocation({ latitude: 51.2036, longitude: 13.0106, accuracy: 15 });
  await page.waitForTimeout(800);
  ok(await away(at) > 20, 'locate: a new position does not pull the map while it is let go');
  await page.getByRole('button', { name: 'Zum Standort' }).click();
  await page.waitForTimeout(900);
  ok(await away({ latitude: 51.2036, longitude: 13.0106 }) < 3, 'locate: followed again, to where the device is now');
  await page.getByRole('button', { name: 'Standort ausblenden' }).click();
  await page.waitForTimeout(400);
  ok(await page.getByRole('button', { name: 'Mein Standort' }).isVisible() && await page.evaluate(() => window.__fmMap.queryRenderedFeatures({ layers: ['me-dot'] }).length === 0), 'locate: hidden again');
  ok(errors.length === 0, `locate: no errors: ${errors.join(' | ')}`);
  await context.close();

  const { context: c2, page: p2, errors: e2 } = await open(390, 844, 'Leitung der Aktion');
  await p2.getByRole('button', { name: 'Mein Standort' }).click();
  await p2.waitForFunction(() => /nicht freigegeben/.test(document.querySelector('.snackbar.open')?.textContent ?? ''), null, { timeout: 10000 });
  ok(await p2.getByRole('button', { name: 'Mein Standort' }).isVisible(), 'locate: not allowed, said so, and the button is back');
  ok(e2.length === 0, `locate denied: no errors: ${e2.join(' | ')}`);
  await c2.close();
}

// 7. what a mark is felt and heard as: the choices stay on the device, and with the tone on a mark is heard
{
  const { context, page, errors } = await open(390, 844, 'Mitglied');
  const settings = async () => { await tile(page, 'Einstellungen'); await page.getByRole('switch', { name: /^Ton/ }).waitFor(); };
  await settings();
  ok(await page.getByRole('switch', { name: /^Ton/ }).getAttribute('aria-checked') === 'false', 'feel: no tone unless asked for');
  await page.getByRole('switch', { name: /^Ton/ }).click();
  const vib = page.getByRole('switch', { name: /^Vibration/ });
  const vibrates = await vib.count() === 1;
  if (vibrates) await vib.click();
  await page.reload();
  await page.waitForSelector('#splash', { state: 'detached' });
  await page.getByText('Mitglied', { exact: true }).first().click();
  await page.waitForFunction(() => window.__fmMap && document.querySelector('.map canvas'));
  await settings();
  ok(await page.getByRole('switch', { name: /^Ton/ }).getAttribute('aria-checked') === 'true', 'feel: the tone stays on after a reload');
  ok(!vibrates || await vib.getAttribute('aria-checked') === 'false', 'feel: vibration stays off after a reload');
  await page.keyboard.press('Escape');
  await work(page);
  // an open house well inside the screen: a dot on a phone (below zoom 16), an area on a desktop
  const house = await page.evaluate(() => {
    const m = window.__fmMap; const c = m.getCanvas().getBoundingClientRect();
    for (const source of ['dots', 'houses']) {
      for (const f of window.__field.all(source)) {
        const key = f.key;
        if (f.s) continue;
        const g = f.geometry; const at = g.type === 'Point' ? g.coordinates : [(g.coordinates[0][0][0] + g.coordinates[0][2][0]) / 2, (g.coordinates[0][0][1] + g.coordinates[0][2][1]) / 2];
        const p = m.project(at);
        if (p.x > 40 && p.x < c.width - 40 && p.y > 140 && p.y < c.height - 160) return { source, key, x: c.x + p.x, y: c.y + p.y };
      }
    }
    return null;
  });
  ok(house, 'feel: an open house on screen');
  await page.mouse.click(house.x, house.y);
  await page.waitForFunction(({ source, key }) => window.__field.state(source, key).s, house);
  ok(await page.evaluate(() => window.__fmSounds) === 1, 'feel: a mark is heard once');
  // "Offen" takes a mark back: the same house, set with Offen, has no status again (B7)
  await page.locator('.bench-paint').click();
  await page.getByRole('radio', { name: 'Offen' }).click();
  ok((await page.locator('.bench-paint').getAttribute('aria-label')) === 'Status: Offen', 'open: "Offen" can be chosen');
  await page.mouse.click(house.x, house.y);
  const back = await page.waitForFunction(({ source, key }) => !window.__field.state(source, key).s, house, { timeout: 5000 }).then(() => true, () => false);
  ok(back, 'open: the marked house is open again');
  ok(errors.length === 0, `feel: no errors: ${errors.join(' | ')}`);
  await context.close();
}
// 7b. a phone that cannot vibrate: no switch for it, the tone says why it is the way
{
  const { context, page, errors } = await open(390, 844, 'Mitglied', false, { noVibrate: true });
  ok(await page.evaluate(() => typeof navigator.vibrate) === 'undefined', 'no vibration: the browser has none');
  await tile(page, 'Einstellungen');
  await page.getByRole('switch', { name: /^Ton/ }).waitFor();
  ok(await page.getByRole('switch', { name: /^Vibration/ }).count() === 0, 'no vibration: no switch offered for it');
  ok(await page.getByRole('switch', { name: /^Ton/ }).getAttribute('aria-checked') === 'false', 'no vibration: the tone is still off unless asked for');
  ok(errors.length === 0, `no vibration: no errors: ${errors.join(' | ')}`);
  await context.close();
}

// 8. the houses of a Gebiet come after "Hier verteilen" (the background thread is slower than the finger): they are drawn when they come
{
  const { context, page, errors } = await open(390, 844, 'Mitglied', false, { slowGround: 1500 });
  const [x, y] = await page.evaluate(() => {
    const m = window.__fmMap; const c = m.getCanvas().getBoundingClientRect();
    const ring = m.querySourceFeatures('fm-areas').find((f) => f.properties.key === 'nordstadt').geometry.coordinates[0];
    const xs = ring.map((p) => m.project(p));
    return [c.x + xs.reduce((a, p) => a + p.x, 0) / xs.length, c.y + xs.reduce((a, p) => a + p.y, 0) / xs.length];
  });
  await page.mouse.click(x, y);
  await page.getByRole('button', { name: /Hier verteilen/ }).first().click();
  await page.waitForSelector('.bench');
  const count = () => page.evaluate(() => ['houses', 'dots'].reduce((n, s) => n + window.__field.all(s).length, 0));
  // the bar and the bench say how far it is before the houses are there, and say the same
  const said = await page.evaluate(() => [document.querySelector('.stand-percent').textContent, document.querySelector('.bench .ring').textContent].map((x) => parseInt(x, 10)));
  ok(said[0] > 0 && said[0] === said[1], `late houses: one number for one Gebiet (${said.join(', ')})`);
  ok(await count() === 0, 'late houses: working before they are there');
  const came = await page.waitForFunction(() => ['houses', 'dots'].some((s) => window.__field.all(s).length > 0), null, { timeout: 8000 }).then(() => true, () => false);
  ok(came, 'late houses: drawn when they come');
  // and in their colours: the Nordstadt of the try-out has houses done already
  const painted = await page.waitForFunction(() => {
    const m = window.__fmMap;
    return ['houses', 'dots'].some((source) => window.__field.all(source).some((f) => f.s));
  }, null, { timeout: 3000 }).then(() => true, () => false);
  ok(painted, 'late houses: in their colours');
  ok(errors.length === 0, `late houses: no errors: ${errors.join(' | ')}`);
  await context.close();
}

// 9. drawing a Gebiet next to another (FEATURES.md B1, B3): a corner that would cross the outline is not set; corners near a neighbour's
//    border snap onto it, so the new Gebiet shares that border instead of overlapping it, and can be saved
{
  const { context, page, errors } = await open(1280, 800, 'Leitung der Aktion');
  const ring = await page.evaluate(() => {
    const m = window.__fmMap; const c = m.getCanvas().getBoundingClientRect();
    const f = m.getSource('fm-areas').serialize().data.features.find((x) => x.properties.key === 'nordstadt');
    return f.geometry.coordinates[0].map((p) => { const q = m.project(p); return [c.x + q.x, c.y + q.y]; });
  });
  // above the Nordstadt (nothing there): the two corners on its north edge are tapped 6 px inside it
  const wx = Math.min(...ring.map((p) => p[0])), ex = Math.max(...ring.map((p) => p[0])), ny = Math.min(...ring.map((p) => p[1]));
  const w = ex - wx;
  const A = [wx + w * 0.2, ny + 6], B = [wx + w * 0.2, ny - 160], C = [wx + w * 0.7, ny - 160], D = [wx + w * 0.7, ny + 6];
  await drawNew(page);
  const corners = async () => Number((await page.locator('.bench-count').textContent()).trim());
  for (const [x, y] of [A, B, C]) { await page.mouse.click(x, y); await page.waitForTimeout(150); }
  ok(await corners() === 3, 'draw: three corners');
  await page.mouse.click(wx + w * 0.02, ny - 80);
  await page.waitForTimeout(200);
  ok(await corners() === 3, 'draw: a corner that would cross the outline is not set');
  ok((await page.locator('.bench-flash').textContent().catch(() => '')).includes('Kreuzt sich'), 'draw: and it says so');
  await page.mouse.click(D[0], D[1]);
  await page.waitForTimeout(150);
  ok(await corners() === 4, 'draw: four corners');
  await page.locator('.bench-go').click();
  await page.getByLabel('Name des Gebiets').fill('Am Rand');
  await page.waitForTimeout(400);
  const save = page.getByRole('button', { name: 'Speichern' });
  ok(await save.isEnabled(), `draw: snapped onto the neighbour's border it overlaps nothing (${(await page.locator(':is(.sheet.open, .shell ~ .page)').textContent()).replace(/\s+/g, ' ').slice(0, 120)})`);
  await save.click();
  const made = await page.waitForFunction(() => /Gebiet angelegt/.test(document.querySelector('.note.open, .bench-flash.quiet')?.textContent ?? ''), null, { timeout: 15000 }).then(() => true, () => false);
  ok(made, 'draw: the Gebiet beside the other is saved');
  await shot(page, 'bench-draw-beside');
  ok(errors.length === 0, `draw beside: no errors: ${errors.join(' | ')}`);
  await context.close();
}

// 9b. round a neighbour's corner (FEATURES.md B1): from the west side of the Südviertel out and round its south-west corner back onto its
//     south side. A straight closing line would cut the corner off the neighbour (refused); the new Gebiet takes the neighbour's border
//     between its two ends, corner included, and is saved
{
  const { context, page, errors } = await open(390, 844, 'Leitung der Aktion');
  // close up on the Südviertel, so that the tapped points lie well away from its corner (near a corner they snap onto it anyway)
  await page.evaluate(() => {
    const m = window.__fmMap;
    const ring = m.getSource('fm-areas').serialize().data.features.find((x) => x.properties.key === 'suedviertel').geometry.coordinates[0];
    const xs = ring.map((p) => p[0]), ys = ring.map((p) => p[1]);
    m.jumpTo({ center: [Math.min(...xs), Math.min(...ys)], zoom: m.getZoom() + 1.6 });
  });
  await page.waitForTimeout(600);
  const box = await page.evaluate(() => {
    const m = window.__fmMap; const c = m.getCanvas().getBoundingClientRect();
    const f = m.getSource('fm-areas').serialize().data.features.find((x) => x.properties.key === 'suedviertel');
    const xs = f.geometry.coordinates[0].map((p) => { const q = m.project(p); return [c.x + q.x, c.y + q.y]; });
    return { w: Math.min(...xs.map((p) => p[0])), e: Math.max(...xs.map((p) => p[0])), n: Math.min(...xs.map((p) => p[1])), s: Math.max(...xs.map((p) => p[1])) };
  });
  const h = box.s - box.n, wd = box.e - box.w;
  await drawNew(page);
  const far = 90; // px from the corner, well beyond where a corner catches a tap
  ok(Math.min(h, wd) > 2 * far, `draw round a corner: the Südviertel is large enough on the screen (${Math.round(wd)} x ${Math.round(h)} px)`);
  for (const [x, y] of [[box.w - 2, box.s - far], [box.w - 50, box.s - far], [box.w - 50, box.s + 50], [box.w + far, box.s + 50], [box.w + far, box.s + 2]]) {
    await page.mouse.click(x, y);
    await page.waitForTimeout(150);
  }
  await page.getByRole('button', { name: 'Fertig' }).click();
  await page.getByLabel('Name des Gebiets').fill('Um die Ecke');
  await page.waitForTimeout(400);
  const save = page.getByRole('button', { name: 'Speichern' });
  ok(await save.isEnabled(), `draw round a corner: it takes the neighbour's border and overlaps nothing (${(await page.locator(':is(.sheet.open, .shell ~ .page)').textContent()).replace(/\s+/g, ' ').slice(0, 120)})`);
  await save.click();
  const corner = await page.waitForFunction(() => {
    const m = window.__fmMap; const all = m.getSource('fm-areas').serialize().data.features;
    const sv = all.find((x) => x.properties.key === 'suedviertel')?.geometry.coordinates[0] ?? [];
    const sw = sv.reduce((a, p) => (p[0] <= a[0] && p[1] <= a[1] ? p : a), sv[0]);
    const made = all.find((x) => x.properties.name === 'Um die Ecke' || String(x.properties.key).startsWith('um-die-ecke'));
    return made && made.geometry.coordinates[0].some((p) => Math.abs(p[0] - sw[0]) < 1e-9 && Math.abs(p[1] - sw[1]) < 1e-9);
  }, null, { timeout: 15000 }).then(() => true, () => false);
  ok(corner, "draw round a corner: the new Gebiet has the neighbour's corner on its border");
  ok(errors.length === 0, `draw round a corner: no errors: ${errors.join(' | ')}`);
  await context.close();
}

// 35. the search (docs/FEATURES.md N1): on a phone the bar stays where it is and the glass turns into the way back; the ground is a page with
//     the hits under the bar and nothing over it. One step closes it: the arrow, Escape, the back button of the device
const hitTitles = (page) => page.locator('.hits .list-headline').allTextContents();
{
  const { context, page, errors } = await open(360, 780, 'Leitung der Aktion');
  const search = page.getByRole('searchbox', { name: 'Suchen oder Befehl' });
  const boxes = () => page.evaluate(() => ['.top .searchbar', '.top .searchbar input', '.search-lead', '.search-lead .icon'].map((s) => { const r = document.querySelector(s).getBoundingClientRect(); return [r.x, r.y, r.height, s.includes('input') ? 0 : r.width]; }));
  const closed = () => page.waitForFunction(() => !document.querySelector('.search-page') && document.activeElement?.tagName !== 'INPUT' && !document.querySelector('.top input').value, null, { timeout: 2000 }).then(() => true, () => false);
  const before = await boxes();
  ok(before[0][0] <= 12 && before[0][3] >= 360 - 24, `search: the bar is as wide as the screen (${before[0][3]} px)`);
  ok(before[2][2] === 48 && before[2][3] === 48, 'search: the glass is 48 px to tap');
  // the finger lands on the field: it is the same field all the time, so the keyboard of a phone comes with the tap
  await page.evaluate(() => { window.__field = document.querySelector('.top input'); });
  await search.click();
  const at = [];
  for (let i = 0; i < 6; i++) { at.push(JSON.stringify(await boxes())); await page.waitForTimeout(60); }
  ok(at.every((b) => b === JSON.stringify(before)), `search: nothing in the bar moves a pixel while it opens (${JSON.stringify(before)} | ${at.find((b) => b !== JSON.stringify(before))})`);
  ok(await page.evaluate(() => document.activeElement === window.__field && window.__field.isConnected), 'search: the field has the focus and is the one that was tapped');
  ok(await page.getByRole('button', { name: 'Suche schließen' }).isVisible() && await page.getByRole('button', { name: 'Leeren' }).count() === 0, 'search: the way back in the bar, nothing to clear yet');
  await search.fill('nord');
  await page.waitForTimeout(300);
  await shot(page, 'search-360');
  ok(await page.evaluate(() => {
    const hits = document.querySelector('.search-page'), top = document.querySelector('.top');
    for (let y = 4; y < innerHeight; y += 12) for (let x = 4; x < innerWidth; x += 12) {
      const el = document.elementFromPoint(x, y);
      if (!hits.contains(el) && !top.contains(el)) return false;
    }
    return hits.getBoundingClientRect().height === innerHeight;
  }), 'search: a page over the whole screen, and nothing floats over it');
  // the best one apart, the others under the name of their kind, at most four of each
  ok((await page.locator('.hits .best .list-headline').allTextContents()).join() === 'Nord', `search: the whole name is the best (${(await hitTitles(page)).join(', ')})`);
  const kinds = await page.locator('.hits section').evaluateAll((all) => all.map((s) => [s.querySelector('h3')?.textContent ?? '', s.querySelectorAll('.list-item').length]));
  ok(kinds[0][0] === '' && kinds[1][0] === 'Gebiete' && kinds.slice(1).every(([h, n]) => h && n >= 1 && n <= 4), `search: the others by kind (${JSON.stringify(kinds)})`);
  // clearing keeps the search open and the keyboard up
  await page.getByRole('button', { name: 'Leeren' }).click();
  ok(await search.inputValue() === '' && await page.evaluate(() => document.activeElement === window.__field), 'search: "Leeren" empties the field and stays in it');
  await search.fill('zzzz');
  ok(await page.getByText('Nichts gefunden.').isVisible(), 'search: nothing found, and it says so');
  // the three ways out, one step each
  await page.getByRole('button', { name: 'Suche schließen' }).click();
  ok(await closed(), 'search: the arrow closes it');
  const length = await page.evaluate(() => history.length);
  await search.click();
  await search.fill('nord');
  await page.keyboard.press('Escape');
  ok(await closed(), 'search: Escape closes it in one step, with words in the field');
  await search.click();
  await search.fill('nord');
  await page.goBack().catch(() => {});
  ok(await closed() && page.url().startsWith(base), 'search: the back button of the device closes it and stays in the app');
  ok(await page.evaluate(() => history.length) <= length + 1, 'search: opening it again and again leaves no steps behind');
  // a tap on the glass opens it too
  await page.getByRole('button', { name: 'Suche öffnen' }).click();
  ok(await page.evaluate(() => document.activeElement === window.__field) && await page.locator('.search-page').isVisible(), 'search: a tap on the glass puts the finger in the field');
  // before anything is typed: the frequent commands; then what was opened, the latest first
  const often = await page.locator('.hits ul[aria-label="Befehle"] .list-headline').allTextContents();
  ok(often.join('|') === 'Lauf starten|Einladen|Neues Gebiet zeichnen|Einstellungen|Hilfe', `search: the frequent commands (${often.join('|')})`);
  ok(await page.locator('.hits ul[aria-label="Zuletzt geöffnet"]').count() === 0, 'search: nothing was opened yet');
  // the way back of the device goes one step at a time through everything that lies over the map, and stays in the app
  await page.keyboard.press('Escape');
  await tile(page, 'Gebiete');
  await page.locator('.page .list-item', { hasText: 'Altstadt' }).click();
  const over = page.locator('.shell ~ .page .page-title');
  await page.getByRole('button', { name: 'Hinweise' }).click();
  const where = async () => { await page.waitForTimeout(250); return await over.count() ? over.textContent() : page.locator('.page .page-title').textContent({ timeout: 300 }).catch(() => 'map'); };
  const way = [await where()];
  for (let i = 0; i < 3; i++) { await page.goBack().catch(() => {}); way.push(await where()); }
  ok(way.join('|') === 'Hinweise|Altstadt|Gebiete|map' && page.url().startsWith(base), `back of the device: one step at a time (${way.join('|')})`);
  ok(await page.evaluate(() => history.state) === 0, 'back of the device: the next one is the browser\'s');
  await search.click();
  // a Gruppe is found by its name and opens its page
  await search.fill('nord');
  await page.keyboard.press('Enter');
  const title = page.locator('.shell ~ .page .page-title');
  await title.waitFor();
  ok(/Nord/.test(await title.textContent()) && await page.locator('.search-page').count() === 0, `search: Enter takes the best one, a Gruppe (${await title.textContent()})`);
  await page.locator('.shell ~ .page .page-back').click();
  await page.waitForTimeout(200);
  ok(await page.locator('.shell ~ .page').count() === 0, 'search: back from there is the map');
  for (const name of ['Nordstadt', 'Südviertel', 'Am Hang', 'Lauf in Nordstadt']) {
    await search.click();
    await search.fill(name);
    await page.locator('.hits .best button').click();
    await title.waitFor();
    await page.keyboard.press('Escape');
    await title.waitFor({ state: 'detached' });
  }
  await search.click();
  const recent = page.locator('.hits ul[aria-label="Zuletzt geöffnet"] .list-headline');
  ok((await recent.allTextContents()).join('|') === 'Lauf in Nordstadt|Am Hang|Südviertel|Nordstadt', `search: the last four opened, the latest first (${(await recent.allTextContents()).join('|')})`);
  await page.waitForTimeout(300);
  await page.evaluate(() => { document.querySelector('.search-page').scrollTop = 0; });
  await shot(page, 'search-recent-360');
  // kept on the device as what tells them apart, never a name; and nothing of it in the diagnostics
  const kept = await page.evaluate(() => Object.entries(localStorage).filter(([k]) => k.startsWith('fm7/recent/')));
  ok(kept.length === 1 && /nordstadt/.test(kept[0][1]) && !/Nordstadt|Südviertel|Am Hang/.test(JSON.stringify(kept)), `search: only ids are kept (${JSON.stringify(kept)})`);
  await search.fill('Mühlenwegsuchwort');
  ok(!/Mühlenwegsuchwort/i.test(await page.evaluate(() => window.__fmDiag())), 'search: what is typed is not in the report');
  // what is gone, or not to be seen, is not shown
  await page.evaluate((k) => localStorage.setItem(k, JSON.stringify([{ Gebiet: 'gibt-es-nicht' }, { Person: 'p-fremd' }, { Gebiet: 'nordstadt' }])), kept[0][0]);
  await page.keyboard.press('Escape');
  await search.click();
  ok((await recent.allTextContents()).join('|') === 'Nordstadt', `search: what is gone stays away (${(await recent.allTextContents()).join('|')})`);
  // a person leads to the team with the name in its field
  await search.fill('schmitd');
  ok((await page.locator('.hits .best .list-headline').allTextContents()).join() === 'Anna Schmidt', 'search: one slip is forgiven');
  await page.keyboard.press('Enter');
  await page.waitForTimeout(400);
  ok((await page.locator('.page .list-item .list-headline').allTextContents()).join() === 'Anna Schmidt', 'search: a person is found in the team');
  await page.locator('.page-back').click();
  // an address: the house opens on the map, and the number itself comes before the longer ones
  await search.click();
  const house = 'Lindenweg 2';
  await search.fill(house);
  await page.waitForFunction((h) => document.querySelector('.hits .best .list-headline')?.textContent === h, house, { timeout: 15000 });
  const numbers = (await hitTitles(page)).filter((t) => t.startsWith('Lindenweg'));
  ok(numbers[0] === 'Lindenweg 2' && numbers.length > 1, `search: the number itself first (${numbers.join(', ')})`);
  await page.keyboard.press('Enter');
  await page.locator('.sheet.open').waitFor();
  ok(/Lindenweg 2$/.test((await page.locator('.sheet.open h2').textContent()).trim()), 'search: the house opens');
  ok(errors.length === 0, `search: no errors: ${errors.join(' | ')}`);
  await context.close();
}
// the way back of the device (platform/back.rs): one step for everything that lies over the map, wherever it was opened, and nothing of the
// app is lost by it
{
  const { context, page, errors } = await open(360, 780, 'Leitung der Aktion');
  const at = () => page.evaluate(() => history.state);
  const steps = async (n) => ok(await page.waitForFunction((n) => history.state === n, n, { timeout: 2000 }).then(() => true, () => false), `back: ${n} steps to go back (${await at()})`);
  const back = async (what, gone) => {
    await page.goBack({ waitUntil: 'commit' }).catch(() => {});
    ok(await page.waitForFunction((s) => !document.querySelector(s), gone, { timeout: 2000 }).then(() => true, () => false) && await page.locator('.shell').count() === 1, `back: closes ${what} and stays in the app`);
  };
  await steps(0);
  await menu(page);
  await back('the tiles', '.menu-tiles.open');
  await page.getByRole('button', { name: 'Markieren' }).click();
  await page.locator('.marker-card').getByRole('button', { name: /^Am Hang/ }).click();
  await page.locator('.marker-card').getByRole('button', { name: /^Ohne Lauf/ }).waitFor();
  await steps(2);
  await back('the second question of the marker', '.marker-card .marker-head button');
  ok(await page.locator('.marker.open').count() === 1 && await page.locator('.marker-card .list-item').count() > 1, 'back: the card stands at its first question');
  await steps(1);
  await back('the card of the marker', '.marker.open');
  // closed at its second question, it begins at the first one again
  await page.getByRole('searchbox', { name: 'Suchen oder Befehl' }).click();
  await page.locator('.hits').getByRole('button', { name: 'Lauf starten' }).click();
  await page.locator('.marker.open').waitFor();
  ok((await page.locator('.marker-card .title-s').textContent()) === 'Lauf starten' && await page.locator('.marker-card .list-item').count() > 1, 'back: the card asks for the Gebiet again');
  await page.keyboard.press('Escape');
  await steps(0);
  // marking: the unfolded bar, then done as with "Fertig"; what was marked is marked
  await page.getByRole('button', { name: 'Markieren' }).click();
  await page.locator('.marker-card').getByRole('button', { name: /^Am Hang/ }).click();
  await page.locator('.marker-card').getByRole('button', { name: /^Ohne Lauf/ }).click();
  await page.locator('.bench-paint').waitFor();
  await steps(1);
  await page.locator('.bench-tool').click();
  await steps(2);
  await back('the unfolded bar', '.bench.unfolded');
  ok(await page.locator('.bench-tool').count() === 1, 'back: the bar folds, the marking goes on');
  await back('the marking', '.bench-paint');
  await steps(0);
  // drawing: a corner at a time, then the drawing
  await drawNew(page);
  await steps(1);
  for (const [x, y] of [[120, 250], [220, 260], [200, 380]]) { await page.mouse.click(x, y); await page.waitForTimeout(350); }
  await steps(4);
  const drawn = () => page.locator('.bench .bench-go').isEnabled();
  ok(await drawn(), 'back: three corners are an outline');
  await page.goBack({ waitUntil: 'commit' }).catch(() => {});
  await steps(3);
  ok(await page.locator('.bench-go').count() === 1 && !await drawn(), 'back: takes the last corner, the drawing goes on');
  for (const n of [2, 1]) { await page.goBack({ waitUntil: 'commit' }).catch(() => {}); await steps(n); }
  ok(await page.locator('.bench-go').count() === 1, 'back: without a corner it still draws');
  await back('the drawing', '.bench-go');
  await steps(0);
  // more corners than have a step of their own: every one is gone back all the same, and none of them ends the drawing
  await drawNew(page);
  const corners = async () => Number((await page.locator('.bench-count').textContent()).replace(/\D/g, ''));
  for (let i = 0; i < 35; i++) { await page.mouse.click(180 + 110 * Math.cos(i * 0.18), 380 + 110 * Math.sin(i * 0.18)); await page.waitForTimeout(40); }
  await steps(31);
  const set = await corners();
  await page.goBack({ waitUntil: 'commit' }).catch(() => {});
  await steps(30);
  // another language makes the screens anew: the corners are still the person's own
  await page.evaluate(() => { window.__oldMap = window.__fmMap; });
  await page.getByRole('searchbox', { name: 'Suchen oder Befehl' }).click();
  await page.locator('.hits').getByRole('button', { name: 'Einstellungen' }).click();
  await page.getByRole('radio', { name: 'English' }).click();
  await page.getByRole('heading', { name: 'Settings' }).waitFor();
  await page.getByRole('radio', { name: 'Deutsch' }).click();
  await page.getByRole('heading', { name: 'Einstellungen' }).waitFor();
  await page.waitForFunction(() => window.__fmMap !== window.__oldMap && window.__fmMap.loaded());
  await page.locator('.page-back').click();
  await page.locator('.bench-count').waitFor();
  await steps(30);
  let gone = 1;
  for (; gone < set && await page.locator('.bench-count').count(); gone++) {
    await page.goBack({ waitUntil: 'commit' }).catch(() => {});
    await page.waitForFunction((n) => (document.querySelector('.bench-count')?.textContent ?? '0').replace(/\D/g, '') === String(n), set - gone - 1, { timeout: 2000 }).catch(() => {});
  }
  ok(set === 35 && gone === set && await corners() === 0, `back: ${gone} of ${set} corners are gone back one by one`);
  await back('the drawing after its last corner', '.bench-go');
  await steps(0);
  // the tiles are left for a page: their step becomes the one of the page
  await tile(page, 'Gebiete');
  await page.locator('.page').waitFor();
  await steps(1);
  await page.getByRole('button', { name: 'Neue Gruppe' }).click();
  await page.locator('.dialog.open').waitFor();
  await steps(2);
  await back('a dialog', '.dialog.open');
  ok(await page.locator('.page').count() === 1, 'back: the page under the dialog stays');
  await page.locator('.page .list-item', { hasText: 'Altstadt' }).click();
  await page.getByRole('button', { name: 'Hinweise' }).click();
  await steps(3);
  // a link into the app over all that, while something is typed: nothing closes, its code is in no step of the history
  await page.locator('.shell ~ .page .page-back').click();
  await page.locator('.shell ~ .page .page-back').click();
  await steps(1);
  await page.getByRole('searchbox', { name: 'Gebiete durchsuchen' }).fill('alt');
  await page.evaluate(() => { location.hash = '#code=ABCDE-FGHJK'; });
  await page.locator('.snackbar.open').waitFor();
  await steps(1);
  ok(await page.locator('.page').count() === 1 && !page.url().includes('#'), `back: a link that is followed closes nothing (${page.url().replace(/code=.*/, 'code=…')})`);
  await page.goForward({ waitUntil: 'commit' }).catch(() => {});
  await page.waitForTimeout(300);
  ok(!page.url().includes('#') && await at() === 1, 'back: and leaves no code in the history, forward leads nowhere');
  // the app starts anew with things open: their steps are not in the way
  await page.reload();
  await page.waitForSelector('#splash', { state: 'detached' });
  await steps(0);
  ok(errors.length === 0, `back: no errors: ${errors.join(' | ')}`);
  await context.close();
}
// the app was opened by the address that asks for the report: that is taken out of the address, and the way back still is one step
{
  const { context, page, errors } = await open(360, 780, 'Leitung der Aktion', false, { ask: 'melden=1' });
  ok(!page.url().includes('melden'), `back report: the address is as it was (${page.url()})`);
  await menu(page);
  await page.goBack({ waitUntil: 'commit' }).catch(() => {});
  ok(await page.waitForFunction(() => !document.querySelector('.menu-tiles.open'), null, { timeout: 2000 }).then(() => true, () => false) && await page.evaluate(() => history.state) === 0 && await page.locator('.shell').count() === 1, 'back report: closes the tiles, the app is still there');
  ok(errors.length === 0, `back report: no errors: ${errors.join(' | ')}`);
  await context.close();
}
// a desktop: the column of details and the ways in it, and the keyboard goes on where it was before the search
{
  const { context, page, errors } = await open(1280, 800, 'Leitung der Aktion');
  const settings = page.locator('.rail-nav').getByRole('button', { name: 'Einstellungen' });
  await settings.focus();
  await page.keyboard.press('Control+k');
  await page.waitForFunction(() => document.activeElement === document.querySelector('.top input'));
  await page.goBack({ waitUntil: 'commit' }).catch(() => {});
  ok(await page.waitForFunction(() => !document.querySelector('.hits') && document.activeElement?.closest('.rail-nav')?.contains(document.activeElement) && document.activeElement.textContent.includes('Einstellungen'), null, { timeout: 2000 }).then(() => true, () => false), 'back desktop: out of the search the keyboard is where it was');
  await settings.click();
  await page.locator('.sheet.open').waitFor();
  await page.goBack({ waitUntil: 'commit' }).catch(() => {});
  ok(await page.locator('.sheet.open').waitFor({ state: 'detached', timeout: 2000 }).then(() => true, () => false) && await page.locator('.panel').count() === 1, 'back desktop: closes the details, the list stays');
  ok(errors.length === 0, `back desktop: no errors: ${errors.join(' | ')}`);
  await context.close();
}
// Ctrl K over the open tiles: they fold for the search
{
  const { context, page, errors } = await open(820, 1180, 'Leitung der Aktion');
  await menu(page);
  await page.keyboard.press('Control+k');
  ok(await page.waitForFunction(() => document.querySelector('.search-page') && !document.querySelector('.menu-tiles.open') && document.activeElement === document.querySelector('.top input'), null, { timeout: 2000 }).then(() => true, () => false), 'search: Ctrl K closes the tiles');
  await page.goBack({ waitUntil: 'commit' }).catch(() => {});
  await page.waitForTimeout(300);
  ok(await page.locator('.search-page, .menu-tiles.open').count() === 0 && await page.evaluate(() => history.state) === 0, 'search: one step back is the map');
  ok(errors.length === 0, `search over the tiles: no errors: ${errors.join(' | ')}`);
  await context.close();
}
// who may not, is not offered it
{
  const { context, page, errors } = await open(360, 780, 'Zuschauen');
  await page.getByRole('searchbox', { name: 'Suchen oder Befehl' }).click();
  const often = await page.locator('.hits ul[aria-label="Befehle"] .list-headline').allTextContents();
  ok(often.join('|') === 'Einstellungen|Hilfe', `search, only looking: no command that is not theirs (${often.join('|')})`);
  await page.keyboard.type('einladen');
  ok(!(await hitTitles(page)).includes('Einladen'), 'search, only looking: nor when asked for');
  ok(errors.length === 0, `search, only looking: no errors: ${errors.join(' | ')}`);
  await context.close();
}
// the desktop: the same hits in a box under the bar, by keyboard alone
{
  const { context, page, errors } = await open(1280, 800, 'Leitung der Aktion');
  const search = page.getByRole('searchbox', { name: 'Suchen oder Befehl' });
  const at = await rect(page, '.top .searchbar');
  await page.keyboard.press('Control+k');
  await page.locator('.search-results').waitFor();
  await page.waitForFunction(() => document.activeElement === document.querySelector('.top input'));
  await page.evaluate(() => Promise.all(document.getAnimations().filter((a) => a.effect.getComputedTiming().iterations !== Infinity).map((a) => a.finished.catch(() => {}))));
  const [bar, box] = [await rect(page, '.top .searchbar'), await rect(page, '.search-results')];
  ok(JSON.stringify(at) === JSON.stringify(bar) && box.x === bar.x && box.w === bar.w && box.y >= bar.b && box.y - bar.b <= 12, `search desktop: Ctrl K opens a box right under the bar (${JSON.stringify([bar, box])})`);
  await page.keyboard.type('nordst');
  await page.waitForTimeout(200);
  const rows = await hitTitles(page);
  const chosen = () => page.locator('.hits [aria-current="true"] .list-headline').allTextContents();
  ok((await chosen()).length === 0, 'search desktop: nothing is chosen by itself');
  await page.keyboard.press('ArrowDown');
  ok((await chosen()).join() === rows[1], `search desktop: down goes on from the best one (${await chosen()} of ${rows.join(', ')})`);
  ok(await page.evaluate(() => document.getElementById(document.activeElement.getAttribute('aria-activedescendant'))?.getAttribute('aria-current')) === 'true', 'search desktop: the field names the chosen row');
  await shot(page, 'search-1280');
  await page.keyboard.press('ArrowUp');
  await page.keyboard.press('ArrowUp');
  ok((await chosen()).join() === rows[0], 'search desktop: up ends at the best one');
  for (let i = 0; i < 40; i++) await page.keyboard.press('ArrowDown');
  ok((await chosen()).join() === rows.at(-1), 'search desktop: down ends at the last one');
  ok(await page.evaluate(() => { const r = document.querySelector('.hits [aria-current="true"]').getBoundingClientRect(), b = document.querySelector('.search-results').getBoundingClientRect(); return r.top >= b.top - 1 && r.bottom <= b.bottom + 1; }), 'search desktop: the chosen row is in sight');
  await page.keyboard.type('a');
  ok((await chosen()).length === 0, 'search desktop: other words, no choice');
  await search.fill('hilfe');
  await page.keyboard.press('Enter');
  await page.locator('.sheet.open').waitFor();
  ok(await page.locator('.sheet.open h2').textContent() === 'Hilfe' && await page.locator('.search-results').count() === 0, 'search desktop: Enter without a choice takes the best one');
  await page.keyboard.press('Meta+k');
  await page.locator('.search-results').waitFor();
  await page.keyboard.press('Escape');
  await page.waitForTimeout(200);
  ok(await page.locator('.search-results').count() === 0 && await page.locator('.sheet.open').count() === 1, 'search desktop: Escape closes the search and nothing else');
  // a press beside it closes it; on the map it does nothing else
  await page.keyboard.press('Control+k');
  await page.locator('.search-results').waitFor();
  await page.locator('.rail-nav').getByRole('button', { name: 'Läufe' }).click();
  await page.waitForTimeout(200);
  ok(await page.locator('.search-results').count() === 0, 'search desktop: a press beside it closes it');
  // the arrow keys take a command too: up from the empty field is the last one
  await page.keyboard.press('Control+k');
  await page.locator('.search-results').waitFor();
  await page.waitForFunction(() => document.activeElement === document.querySelector('.top input'));
  await page.keyboard.press('ArrowUp');
  ok((await chosen()).join() === 'Hilfe', `search desktop: up from the empty field is the last command (${await chosen()})`);
  await search.fill('x');
  await search.fill('');
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('ArrowDown');
  ok((await chosen()).join() === 'Einladen', `search desktop: down goes one by one (${await chosen()})`);
  ok(errors.length === 0, `search desktop: no errors: ${errors.join(' | ')}`);
  await context.close();
}
// 19. the corners of the map on a phone: only what the rights allow, tiles that fit every screen, the flag, and how far it is in the search bar
for (const [persona, can, places] of [
  ['Zuschauen', 'Mein Standort', 'Läufe|Gebiete|Fortschritt|Hilfe|Einstellungen'],
  ['Mitglied', 'Mein Standort|Lauf starten|Markieren', 'Läufe|Gebiete|Team|Fortschritt|Hilfe|Einstellungen'],
]) {
  for (const [w, h] of [[360, 640], [320, 568], [740, 360]]) {
    const { context, page, errors } = await open(w, h, persona);
    const acts = (await page.locator('.workbar .acts button').evaluateAll((bs) => bs.map((b) => b.getAttribute('aria-label')))).join('|');
    ok(acts === can, `corners: ${persona} at ${w} px is offered what they may do (${acts})`);
    await menu(page);
    await page.waitForTimeout(500);
    ok((await tiles(page)).join('|') === places, `corners: the tiles of ${persona}`);
    const cut = await page.evaluate(() => {
      const box = document.querySelector('.menu-tiles');
      const over = [...document.querySelectorAll('.tile')].filter((t) => [...t.children].some((c) => c.scrollWidth > c.clientWidth + 1 || c.getBoundingClientRect().right > t.getBoundingClientRect().right - 8));
      return [...over.map((t) => t.textContent), ...(box.scrollHeight > box.clientHeight + 1 || box.scrollWidth > box.clientWidth + 1 ? ['scrolls'] : [])].join(', ');
    });
    ok(cut === '', `corners: every tile holds its words at ${w}x${h} (${cut})`);
    ok(errors.length === 0, `corners: no errors: ${errors.join(' | ')}`);
    await context.close();
  }
}
{
  const { context, page, errors } = await open(360, 740, 'Leitung der Aktion');
  const place = page.locator(':is(.sheet.open, .shell ~ .page)');
  // at rest: all Gebiete together, the thin line as long as the number says; a tap opens the list
  const stand = page.locator('.stand');
  const line = await page.evaluate(() => {
    const box = document.querySelector('.stand-line').getBoundingClientRect(), line = getComputedStyle(document.querySelector('.stand-line'), '::after');
    return { low: Math.abs(document.querySelector('.top .searchbar').getBoundingClientRect().bottom - box.bottom) < 1 && line.bottom === '0px', h: parseFloat(line.height), share: Math.round(new DOMMatrix(line.transform).a * 100),
      says: parseInt(document.querySelector('.stand-percent').textContent, 10) };
  });
  ok(line.low && line.h === 3 && line.says > 0 && Math.abs(line.share - line.says) <= 1, `corners: the line at the lower edge of the bar (${JSON.stringify(line)})`);
  ok(/^Gebiete, \d+ %$/.test(await stand.getAttribute('aria-label')), 'corners: the bar says how far all of it is');
  await stand.click();
  await page.locator('.under .page').getByText('Südviertel').first().waitFor();
  await page.keyboard.press('Escape');
  // the flag asks for the Gebiet, then leads to the page that starts a Lauf there
  await page.getByRole('button', { name: 'Lauf starten' }).click();
  await page.waitForTimeout(400);
  const rows = await page.locator('.marker-card .list-item .list-headline').allTextContents();
  ok(rows.includes('Am Hang') && !rows.includes('Neues Gebiet zeichnen'), `corners: the flag asks which Gebiet (${rows.join(', ')})`);
  await shot(page, 'corners-flag');
  await page.locator('.marker-card').getByRole('button', { name: /^Am Hang/ }).click();
  await place.getByRole('button', { name: 'Lauf starten' }).waitFor();
  ok(/Am Hang/.test(await place.textContent()), 'corners: and leads to the page that starts it');
  await page.keyboard.press('Escape');
  await page.waitForTimeout(400);
  // while working: the Gebiet by its name, a tap opens it
  await work(page);
  ok(/^Nordstadt, \d+ %$/.test(await stand.getAttribute('aria-label')), 'corners: while working the bar names the Gebiet');
  ok(await page.locator('.stand-name').evaluate((n) => n.scrollWidth <= n.clientWidth), 'corners: and there is room for its name');
  await shot(page, 'corners-working');
  await stand.click();
  await place.getByText('Nordstadt').first().waitFor();
  ok(errors.length === 0, `corners: no errors: ${errors.join(' | ')}`);
  await context.close();
}

// 6. a fault: the app cannot go on, the person is told and offered a reload, and the reload works
{
  const { context, page } = await open(390, 844, 'Leitung der Aktion');
  await page.evaluate(() => { try { window.__fmFail(); } catch { /* the fault itself */ } });
  await page.locator('#crash').waitFor();
  ok(await page.getByRole('alertdialog', { name: 'Etwas ist schiefgelaufen' }).isVisible(), 'fault: the person is told');
  ok(/Probe-Aktion beginnt danach von vorn/.test(await page.locator('#crash').textContent()), 'fault: in the try-out it promises nothing it does not keep');
  await shot(page, 'crash');
  await page.getByRole('link', { name: 'Neu laden' }).click();
  await page.waitForSelector('#splash', { state: 'detached' });
  ok(await page.locator('#crash').count() === 0 && await page.getByText('Leitung der Aktion', { exact: true }).first().isVisible(), 'fault: the reload starts the app again');
  await context.close();
}

// 28. the help: what somebody can do something with, found by its words, and the way to install the app
{
  const help = async (page) => {
    await tile(page, 'Einstellungen');
    await page.locator(':is(.sheet.open, .shell ~ .page)').getByRole('button', { name: 'Hilfe', exact: true }).click();
    await page.locator('.disclosures').first().waitFor();
    return page.locator(':is(.sheet.open, .shell ~ .page)');
  };
  const has = (sheet, question) => sheet.locator('summary', { hasText: question }).count().then((n) => n === 1);
  {
    const { context, page, errors } = await open(390, 844, 'Leitung der Aktion');
    const sheet = await help(page);
    const field = sheet.getByRole('searchbox', { name: 'Hilfe durchsuchen' });
    const top = async () => Math.round((await field.boundingBox()).y);
    // the sheet springs a little too far as it opens: measured is where it comes to rest
    await sheet.evaluate((el) => Promise.all(el.getAnimations().map((x) => x.finished)));
    const [at, head] = [await top(), (await sheet.locator('.sheet-head, .page-title').boundingBox())];
    ok(at >= head.y + head.height, `help: it opens at its top, however far the settings were scrolled (field at ${at})`);
    ok(await has(sheet, 'Wie lade ich jemanden ein?') && !(await has(sheet, 'Wie kommt jemand dazu?')), 'help: who runs the Aktion reads how to invite');
    const answer = sheet.getByText('Ein ganzer Wischzug zählt als ein Schritt.');
    ok(!(await answer.isVisible()), 'help: an answer is folded away');
    await sheet.locator('summary', { hasText: 'Wie nehme ich etwas zurück?' }).click();
    ok(await answer.isVisible(), 'help: a tap on the question folds it out');
    await sheet.locator('.sheet-body, .page-scroll').evaluate((el) => { el.scrollTop = 0; });
    await field.fill('gps');
    await page.waitForTimeout(100);
    ok((await sheet.locator('summary').allTextContents()).join() === 'Wer sieht meinen Standort?' && await sheet.getByText('die App sendet ihn niemandem').isVisible(), 'help: the one question that fits is found and open');
    ok(await top() === at, `help: the field stays where it is while the answers change (${at} to ${await top()})`);
    await sheet.getByRole('button', { name: 'Suche leeren' }).click();
    ok(await field.evaluate((el) => el === document.activeElement), 'help: once emptied the field is still the one that is typed into');
    await field.fill('xylophon');
    await sheet.getByRole('button', { name: 'Alle Fragen zeigen' }).click();
    ok(await sheet.locator('summary').count() > 20, 'help: nothing found, and one tap back to all of it');
    await field.fill('gps');
    await field.press('Escape');
    ok(await sheet.isVisible() && await sheet.locator('summary').count() > 20, 'help: Escape empties the field first');
    await field.press('Escape');
    await sheet.locator('.page-title', { hasText: 'Einstellungen' }).waitFor();
    ok(await page.locator('.disclosures').count() === 0, 'help: the next Escape goes back to the settings it came from');
    await sheet.getByRole('button', { name: 'Hilfe', exact: true }).click();
    await page.locator('.disclosures').first().waitFor();
    // the way to install: this device first, the button only once the browser offers it
    await sheet.getByRole('button', { name: 'Als App installieren' }).click();
    const button = sheet.getByRole('button', { name: 'Installieren', exact: true });
    const device = await sheet.getByRole('radio', { checked: true }).textContent();
    ok(device.trim() === 'PC' && !(await button.isVisible()), `install: the device of this browser is chosen (${device.trim()}), no button without an offer`);
    const offer = () => page.evaluate(() => { const e = new Event('beforeinstallprompt', { cancelable: true }); e.prompt = () => { window.asked = (window.asked ?? 0) + 1; return Promise.resolve({ outcome: 'accepted' }); }; window.dispatchEvent(e); window.stopped = e.defaultPrevented; });
    await offer();
    await button.click();
    await page.waitForTimeout(100);
    ok(!(await button.isVisible()), 'install: asked once, the button is gone (the browser said no: it has nothing more to ask)');
    await offer();
    await button.waitFor();
    ok(await page.evaluate(() => window.asked === 1 && window.stopped), 'install: the button lets the browser ask, which does not ask by itself');
    await page.evaluate(() => window.dispatchEvent(new Event('appinstalled')));
    await sheet.getByText('Die App ist auf diesem Gerät schon installiert.').waitFor();
    ok(!(await button.isVisible()) && await sheet.locator('.steps').count() === 0, 'install: once it is there neither a button nor steps are left');
    await sheet.getByRole('radio', { name: 'iPhone' }).click();
    ok(await sheet.locator('.step').count() === 3, "install: the way for somebody else's device is still there");
    await shot(page, 'install');
    ok(errors.length === 0, `help: no errors: ${errors.join(' | ')}`);
    await context.close();
  }
  {
    const { context, page } = await open(390, 844, 'Mitglied');
    const sheet = await help(page);
    ok(!(await has(sheet, 'Wie lade ich jemanden ein?')) && !(await has(sheet, 'Wie lege ich ein Gebiet an?')) && await has(sheet, 'Wie kommt jemand dazu?'), 'help: a member reads nothing about what only others may do');
    ok(!(await has(sheet, 'Wie bekomme ich ein Teilgebiet?')), 'help: nor about taking over, while nothing to collect in is given to their Gruppe');
    await context.close();
  }
}

// 27. joining with a QR code: the one the window of an invitation shows is held in front of a (made-up) camera, and the first screen reads it.
//     Before the pictures of a camera there is a code typed or pasted; a camera that is not allowed says so and leaves the field.
{
  // what the window shows: the picture of the code as the camera would see it, 640 × 480, grey, on a table
  const { context, page } = await open(360, 740, 'Leitung der Aktion');
  await tile(page, 'Team');
  await page.locator('.page').getByRole('button', { name: 'Einladen' }).click();
  await page.getByRole('button', { name: 'QR-Code zeigen' }).click();
  const shown = page.getByRole('img', { name: 'QR-Code der Einladung' });
  await shown.waitFor();
  const code = (await page.locator('.invite-code').textContent()).trim();
  await shot(page, 'invite-qr');
  const own = await shown.evaluate((svg) => ({ side: svg.viewBox.baseVal.width, path: svg.querySelector('path').getAttribute('d') }));
  const seen = (code) => page.evaluate((code) => {
    const canvas = Object.assign(document.createElement('canvas'), { width: 640, height: 480 });
    const c = canvas.getContext('2d');
    c.fillStyle = '#8a8a8a';
    c.fillRect(0, 0, 640, 480);
    if (code) {
      const { side, path } = code;
      c.translate(320, 240); c.rotate(0.2); c.scale(300 / side, 300 / side); c.translate(-side / 2, -side / 2);
      c.fillStyle = '#ffffff'; c.fillRect(0, 0, side, side);
      c.fillStyle = '#000000'; c.fill(new Path2D(path));
    }
    const px = c.getImageData(0, 0, 640, 480).data;
    return Array.from({ length: 640 * 480 }, (_, i) => px[i * 4]);
  }, code);
  const film = async (grey) => {
    const file = join(await mkdtemp(join(tmpdir(), 'fm-camera-')), 'camera.y4m');
    const frame = Buffer.concat([Buffer.from('FRAME\n'), Buffer.from(grey), Buffer.alloc(640 * 480 / 2, 128)]);
    await writeFile(file, Buffer.concat([Buffer.from('YUV4MPEG2 W640 H480 F10:1 Ip A1:1 C420jpeg\n'), frame, frame]));
    return file;
  };
  const [withCode, without, withOther] = [await film(await seen(own)), await film(await seen(null)), await film(await seen(codePath(OTHER_CODE)))];
  await context.close();

  /** The first screen of a server where nobody is signed in, on a phone with this camera (`null`: the person does not allow it). */
  const first = async (camera, { signedIn = false, refuses = false, hash = '', userAgent = undefined } = {}) => {
    const args = ['--use-fake-device-for-media-stream', ...(camera ? ['--use-fake-ui-for-media-stream', `--use-file-for-fake-video-capture=${camera}`] : ['--use-fake-ui-for-media-stream=deny'])];
    const own = await chromium.launch({ args });
    const ctx = await own.newContext({ viewport: { width: 360, height: 740 }, hasTouch: true, isMobile: true, serviceWorkers: 'block', userAgent });
    const p = await ctx.newPage();
    const [errors, sent] = [[], []];
    p.on('pageerror', (e) => errors.push(String(e)));
    p.on('console', (m) => { if (/panicked|Content Security Policy/.test(m.text())) errors.push(m.text()); });
    let known = signedIn;
    await p.route('**/v6/**', (route) => {
      const path = new URL(route.request().url()).pathname;
      const json = (status, body) => route.fulfill({ status, contentType: 'application/json', body: JSON.stringify(body) });
      if (path === '/v6/me') return known ? json(200, { person: { id: 'p1', display_name: 'Mio' }, grants: [] }) : json(401, { error: { code: 'unauthenticated' } });
      if (path === '/v6/invites/redeem') {
        sent.push(route.request().postDataJSON());
        if (refuses) return json(404, { error: { code: 'invite_invalid' } });
        known = true;
        return json(200, {});
      }
      return json(200, { aktionen: [] });
    });
    // every camera that was switched on, to see that it goes off again
    await p.addInitScript(() => {
      window.__tracks = [];
      const real = navigator.mediaDevices.getUserMedia.bind(navigator.mediaDevices);
      navigator.mediaDevices.getUserMedia = async (wanted) => { const s = await real(wanted); window.__tracks.push(...s.getTracks()); return s; };
    });
    await p.goto(`${base}?debug${hash}`);
    await p.waitForSelector('#splash', { state: 'detached' });
    const field = p.getByLabel('Einladungscode');
    await field.waitFor();
    const camerasOn = () => p.evaluate(() => [window.__tracks.length, window.__tracks.filter((t) => t.readyState === 'live').length].join('/'));
    return { own, p, field, errors, sent, camerasOn, scan: () => p.getByRole('button', { name: 'QR scannen' }).click(), scanner: p.getByRole('dialog', { name: 'QR scannen' }) };
  };

  {
    const { own, p, field, errors, sent, camerasOn, scan, scanner } = await first(withCode);
    await scan();
    await scanner.waitFor();
    await scanner.waitFor({ state: 'detached', timeout: 15000 });
    ok(await field.inputValue() === code, `scan: the code of the picture is in the field (${await field.inputValue()} for ${code})`);
    ok(await camerasOn() === '1/0', `scan: the camera is off again (${await camerasOn()} on)`);
    ok(await p.getByRole('button', { name: 'Beitreten' }).isDisabled(), 'scan: somebody new says their name first');
    await p.getByLabel('Dein Name').fill('Mio');
    await shot(p, 'join-filled');
    await p.getByRole('button', { name: 'Beitreten' }).click();
    await p.getByText('Hallo Mio').waitFor();
    ok(JSON.stringify(sent) === JSON.stringify([{ code, display_name: 'Mio' }]), `scan: joined with it (${JSON.stringify(sent)})`);
    ok(errors.length === 0, `scan: no errors: ${errors.join(' | ')}`);
    await own.close();
  }
  {
    // nothing to read: it goes on looking; closing it, and leaving the app, switches the camera off
    const { own, p, field, errors, camerasOn, scan, scanner } = await first(without);
    await scan();
    await p.locator('.scanner video.on').waitFor();
    await p.waitForTimeout(1200);
    ok(await scanner.isVisible() && await camerasOn() === '1/1', `scan: without a code it goes on looking (${await camerasOn()} on)`);
    await shot(p, 'scanner');
    await scanner.getByRole('button', { name: 'Schließen' }).click();
    await scanner.waitFor({ state: 'detached' });
    ok(await camerasOn() === '1/0' && await field.inputValue() === '', `scan: closed, the camera is off (${await camerasOn()} on)`);
    ok(await p.evaluate(() => document.activeElement?.textContent) === 'QR scannen', 'scan: closed, the focus is back on its button');
    // the way back of the phone closes the scanner, not the app; closed another way, it leaves no step behind
    const steps = () => p.evaluate(() => history.length);
    const at = await steps();
    await scan();
    await p.locator('.scanner video.on').waitFor();
    await p.evaluate(() => history.back());
    await scanner.waitFor({ state: 'detached', timeout: 3000 }).catch(() => {});
    ok(await scanner.count() === 0 && await field.isVisible() && await camerasOn() === '2/0', `scan: "back" closes the scanner and stays in the app (${await camerasOn()} on)`);
    ok(await steps() === at, `scan: and the history does not grow (${at}, ${await steps()})`);
    // opened again in the very moment it closes: it stays open, and "back" still belongs to it
    await scan();
    await p.locator('.scanner video.on').waitFor();
    await p.evaluate(async () => {
      document.querySelector('.scanner-foot button').click();
      while (document.querySelector('.scanner')) await Promise.resolve().then(() => new Promise((r) => { const c = new MessageChannel(); c.port1.onmessage = r; c.port2.postMessage(0); }));
      document.querySelector('.join-actions .btn').click();
    });
    await p.waitForTimeout(400);
    ok(await scanner.isVisible(), 'scan: opened again at once, it stays open');
    await p.evaluate(() => history.back());
    await scanner.waitFor({ state: 'detached', timeout: 3000 }).catch(() => {});
    ok(await scanner.count() === 0 && await field.isVisible(), 'scan: and "back" closes it');
    await scan();
    await p.locator('.scanner video.on').waitFor();
    await p.evaluate(() => {
      Object.defineProperty(document, 'hidden', { configurable: true, get: () => true });
      document.dispatchEvent(new Event('visibilitychange', { bubbles: true }));
    });
    await scanner.waitFor({ state: 'detached', timeout: 3000 }).catch(() => {});
    ok(/^\d\/0$/.test(await camerasOn()), `scan: the app goes into the background, the camera goes off (${await camerasOn()} on)`);
    // a whole link pasted into the field is as good as its code
    await field.fill(`https://flyer.example/#code=${code}`);
    ok(await field.inputValue() === code, `join: a pasted link becomes its code (${await field.inputValue()})`);
    await field.fill('abc');
    ok(await field.inputValue() === 'ABC' && await p.getByLabel('Dein Name').count() === 0, 'join: half a code asks for nothing more');
    ok(errors.length === 0, `scan: no errors: ${errors.join(' | ')}`);
    await own.close();
  }
  {
    const { own, p, field, errors, scan, scanner } = await first(null);
    await scan();
    await scanner.getByText('Die Kamera ist für diese Seite gesperrt.').waitFor({ timeout: 5000 }).catch(() => {});
    ok((await scanner.textContent()).includes('Die Kamera ist für diese Seite gesperrt.'), `scan: a camera that is not allowed says so (${await scanner.textContent()})`);
    await shot(p, 'scanner-denied');
    await scanner.getByRole('button', { name: 'Code eingeben' }).click();
    await scanner.waitFor({ state: 'detached' });
    ok(await field.evaluate((el) => el === document.activeElement), 'scan: and leads to the field instead');
    await scan();
    await scanner.waitFor();
    await p.keyboard.press('Escape');
    await scanner.waitFor({ state: 'detached', timeout: 3000 }).catch(() => {});
    ok(await scanner.count() === 0 && errors.length === 0, `scan: Escape closes it: ${errors.join(' | ')}`);
    await own.close();
  }
  {
    // the menu of a restaurant: it says so, stays, and nothing of it gets into the field
    const { own, p, field, errors, camerasOn, scan, scanner } = await first(withOther);
    await scan();
    await scanner.getByText('Keine Einladung').waitFor({ timeout: 8000 }).catch(() => {});
    ok(await scanner.getByText('Keine Einladung').isVisible() && await camerasOn() === '1/1' && await field.inputValue() === '', `scan: a code that is no invitation is named, and it goes on (${await camerasOn()} on)`);
    await shot(p, 'scanner-other');
    // the camera is taken away
    await p.evaluate(() => { for (const t of window.__tracks) t.stop(); });
    await scanner.getByText('Keine freie Kamera gefunden.').waitFor({ timeout: 3000 }).catch(() => {});
    ok(await scanner.getByText('Keine freie Kamera gefunden.').isVisible() && errors.length === 0, `scan: a camera that goes away is named: ${errors.join(' | ')}`);
    await own.close();
  }
  {
    // a link on an iPhone opens in Safari, never in the app on the home screen: both ways are offered, and the code goes over by hand
    const userAgent = 'Mozilla/5.0 (iPhone; CPU iPhone OS 18_7 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Mobile/15E148 Safari/604.1';
    const { own, p, field, errors, sent } = await first(without, { hash: `#code=${code}`, userAgent });
    await p.context().grantPermissions(['clipboard-read', 'clipboard-write']);
    await p.getByLabel('Dein Name').fill('Mio');
    await p.getByRole('button', { name: 'Ich habe die App' }).click();
    ok((await p.locator('.join-code').textContent()).trim() === code && await field.count() === 0, 'join: who has the app sees the code to take along');
    ok(await p.waitForFunction(() => document.activeElement?.classList.contains('join-card'), null, { timeout: 3000 }).then(() => true, () => false), 'join: the keyboard and a screen reader go on there');
    await shot(p, 'join-app');
    await p.getByRole('button', { name: 'Code kopieren' }).click();
    await p.getByRole('button', { name: 'Code kopiert' }).waitFor({ timeout: 3000 });
    ok(await p.evaluate(() => navigator.clipboard.readText()) === code && sent.length === 0, 'join: one tap copies it, and nothing is redeemed here');
    await p.getByRole('button', { name: 'Hier mitmachen' }).click();
    ok(await field.inputValue() === code && await p.getByLabel('Dein Name').inputValue() === 'Mio', 'join: back to joining here, as it was');
    await shot(p, 'join-iphone');
    ok(errors.length === 0, `join: no errors on an iPhone: ${errors.join(' | ')}`);
    await own.close();
  }
  {
    // somebody already known, with a link: let in without a tap (the rest of the way in is in app-flow.mjs), and the code is gone then
    const { own, p, field, errors, sent } = await first(without, { signedIn: true, hash: `#code=${code}` });
    ok(JSON.stringify(sent.map((s) => s.code.replace('-', ''))) === JSON.stringify([code.replace('-', '')]) && await field.inputValue() === '', `join: a link is redeemed once, without a question (${sent.length}, "${await field.inputValue()}")`);
    ok(!p.url().includes('code'), `join: and leaves the address (${new URL(p.url()).hash})`);
    ok(errors.length === 0, `join: no errors: ${errors.join(' | ')}`);
    await own.close();
  }
  {
    // a link that is worth nothing: asked once, the code stands in its field with the reason, and no name is asked
    const { own, p, field, errors, sent } = await first(without, { signedIn: true, refuses: true, hash: `#code=${code}` });
    await p.getByText('Diesen Code gibt es nicht').waitFor({ timeout: 5000 }).catch(() => {});
    ok(await p.getByText('Diesen Code gibt es nicht').isVisible() && await field.inputValue() === code && sent.length === 1, `join: a refused link says why (${sent.length}, "${await field.inputValue()}")`);
    ok(await p.getByLabel('Dein Name').count() === 0 && errors.length === 0, `join: who is signed in is not asked for a name: ${errors.join(' | ')}`);
    await own.close();
  }
}

// 28. a link that comes while something is begun: it waits, longer than its message stands, until that is done or the person says so
{
  // (from now on there is a server, where nobody is signed in: its first screen takes the code)
  const served = (page) => page.route('**/v6/me', (r) => r.fulfill({ status: 401, contentType: 'application/json', body: '{"error":{"code":"unauthenticated"}}' }));
  const link = (page) => page.evaluate(() => { location.hash = '#code=ABCDE-FGHJK'; });
  const drawing = async () => {
    const all = await open(360, 740, 'Leitung der Aktion');
    const { page } = all;
    await served(page);
    await drawNew(page);
    for (const [x, y] of [[100, 300], [200, 300], [200, 400]]) await page.mouse.click(x, y);
    await link(page);
    await page.locator('.snackbar.open', { hasText: 'Eine Einladung wartet' }).waitFor({ timeout: 5000 }).catch(() => {});
    return all;
  };
  const corners = async (page) => (await page.locator('.bench-count').textContent().catch(() => '')).trim();
  const arrived = (page) => page.getByLabel('Einladungscode').waitFor({ timeout: 5000 }).then(() => page.getByLabel('Einladungscode').inputValue(), () => '');
  {
    const { context, page, errors } = await drawing();
    ok(await page.locator('.snackbar.open', { hasText: 'Eine Einladung wartet' }).isVisible() && await corners(page) === '3', 'link: a drawing goes on, and it is told that an invitation waits');
    await page.waitForFunction(() => !document.querySelector('.snackbar.open'), null, { timeout: 15000 });
    await page.waitForTimeout(1500);
    ok(await corners(page) === '3' && await page.locator('.snackbar.open').count() === 0, 'link: it is told once, and the drawing stays');
    await page.getByRole('button', { name: 'Abbrechen' }).click();
    ok(await arrived(page) === 'ABCDE-FGHJK', 'link: the drawing done, it goes on by itself');
    ok(errors.length === 0, `link: no errors: ${errors.join(' | ')}`);
    await context.close();
  }
  {
    const { context, page, errors } = await drawing();
    await page.locator('.snackbar.open').getByRole('button', { name: 'Öffnen' }).click();
    ok(await arrived(page) === 'ABCDE-FGHJK', 'link: or at once, when the person says so');
    await page.getByRole('button', { name: /^Leitung der Aktion/ }).click();
    await page.waitForSelector('.shell');
    ok(await page.locator('.bench').count() === 0, 'link: and nothing of the drawing is left in the next Aktion');
    ok(errors.length === 0, `link: no errors: ${errors.join(' | ')}`);
    await context.close();
  }
  // nothing begun: a list beside the map, or over it, holds no link up
  for (const width of [390, 1280]) {
    const { context, page, errors } = await open(width, 800, 'Leitung der Aktion');
    await served(page);
    if (width < 600) await tile(page, 'Gebiete');
    await link(page);
    ok(await arrived(page) === 'ABCDE-FGHJK' && errors.length === 0, `link: with the list open at ${width} it leads on at once: ${errors.join(' | ')}`);
    await context.close();
  }
  // a finger drawing on the map: it draws to the end
  {
    const { context, page, errors } = await open(390, 844, 'Mitglied');
    await served(page);
    await work(page);
    await page.locator('.bench-tool').tap();
    await page.getByRole('radio', { name: 'Wischen' }).tap();
    await page.waitForTimeout(400);
    const cdp = await context.newCDPSession(page);
    const touch = (type, ...points) => cdp.send('Input.dispatchTouchEvent', { type, touchPoints: points.map(([x, y]) => ({ x, y })) });
    await touch('touchStart', [195, 380]);
    await page.waitForTimeout(300);
    await touch('touchMove', [200, 385]);
    await link(page);
    await page.waitForTimeout(1500);
    ok(await page.locator('.bench').count() === 1, 'link: a line under the finger is not torn off');
    for (let i = 1; i < 6; i++) await touch('touchMove', [200 + i * 8, 385]);
    await touch('touchEnd');
    ok(await arrived(page) === 'ABCDE-FGHJK' && errors.length === 0, `link: the finger lifted, it goes on: ${errors.join(' | ')}`);
    await context.close();
  }
}

// 27. how far everybody is (FEATURES.md W11): the feed with every Gebiet, the timeline of one whose shares add up to its number, and for the
//     Leitung the comparison with a table to keep; a member is offered no comparison
/** The houses on the map in the colours of the Läufe, and what the points of the timeline say of each colour. */
const laufColours = (page) => {
  const byColour = () => page.evaluate(() => {
    const m = window.__fmMap;
    const state = (sourceLayer, id) => m.getFeatureState({ source: 'fm-field', sourceLayer, id }).l;
    const houses = new Map(m.queryRenderedFeatures({ layers: ['houses-fill', 'dots'] }).map((f) => [f.id, state(f.sourceLayer, f.id)]));
    const map = {};
    for (const l of houses.values()) if (l != null && l !== 10) map[l - 11] = (map[l - 11] ?? 0) + 1;
    const points = {};
    for (const z of document.querySelectorAll('.zeitleiste .zeit')) {
      const n = parseInt(z.querySelector('.zeit-anteil .list-support')?.textContent ?? '0', 10);
      const colour = z.querySelector('.zeit-punkt').getAttribute('style').match(/--lauf-(\d)/)[1];
      if (n > 0) points[colour] = (points[colour] ?? 0) + n;
    }
    return { map: JSON.stringify(map), points: JSON.stringify(points), told: [...houses.values()].filter((l) => l != null).length };
  });
  const settles = async (is) => { let seen; for (let i = 0; i < 40; i++) { seen = await byColour(); if (is(seen)) return [true, seen]; await page.waitForTimeout(150); } return [false, seen]; };
  return { byColour, settles };
};
for (const persona of ['Leitung der Aktion', 'Mitglied']) {
  const { context, page, errors } = await open(360, 780, persona);
  const lead = persona !== 'Mitglied';
  const feed = async () => {
    const search = page.locator('.top .searchbar input');
    await search.click();
    await search.fill('Fortschritt');
    await page.locator('.hits .list-item', { hasText: 'Fortschritt' }).first().click();
    await page.locator('.bilanz-stand').waitFor();
  };
  await feed();
  const rows = await page.locator('.bilanz .list-item').allTextContents();
  ok(rows.length === 4 && rows.some((r) => /Südviertel.*2 Läufe, zuletzt/.test(r)) && rows.some((r) => /Nordstadt.*Läuft/.test(r)), `bilanz ${persona}: every Gebiet with its ended Läufe (${rows.join(' | ')})`);
  ok(await page.locator('.bilanz').getByRole('button', { name: 'Auswertung' }).count() === (lead ? 1 : 0), `bilanz ${persona}: the comparison is ${lead ? 'offered' : 'not offered'}`);
  // by day, for whoever wants it: the ended Läufe one under the other, and the choice stays
  const byDay = page.locator('.bilanz').getByRole('button', { name: 'Nach Tag' });
  ok(await byDay.getAttribute('aria-pressed') === 'false', `bilanz ${persona}: the feed stands by Gebiet at first`);
  await byDay.click();
  await page.locator('.bilanz .list-headline', { hasText: 'Am Hang' }).waitFor();
  const days = await page.locator('.bilanz section').evaluateAll((all) => all.map((s) => [s.querySelector('h3').textContent, s.querySelectorAll('.list-item').length]));
  const dates = days.map(([day]) => { const [d, m] = day.split('.').map(Number); return new Date(new Date().getFullYear() - (m > new Date().getMonth() + 1 ? 1 : 0), m - 1, d).getTime(); });
  ok(days.reduce((n, [, laeufe]) => n + laeufe, 0) === 6 && dates.every((d, i) => i === 0 || d < dates[i - 1]), `bilanz ${persona}: all six ended Läufe by day, the latest first (${days.join(' | ')})`);
  // (how many are done in the try-out Aktion is diced: in the small Gebiet „Am Hang“ a Lauf may have done none, and then no number stands there)
  const said = await page.locator('.bilanz .list-item').allTextContents();
  ok(said.every((r) => /Personen? · /.test(r)) && said.filter((r) => /\d+ fertig/.test(r)).length >= 5, `bilanz ${persona}: each says how many were out, how long and how many houses (${said.join(' | ')})`);
  await page.locator('.bilanz .list-item').first().click();
  ok(await page.locator('.lauf-sheet').waitFor({ timeout: 4000 }).then(() => true, () => false), `bilanz ${persona}: a tap opens the Lauf`);
  await page.locator('.shell ~ .page').getByRole('button', { name: 'Zurück' }).click();
  await byDay.waitFor();
  ok(await byDay.getAttribute('aria-pressed') === 'true', `bilanz ${persona}: the feed comes back by day`);
  await byDay.click();
  await page.locator('.bilanz .list-item', { hasText: 'Nordstadt' }).click();
  await page.locator('.zeit-plus').first().waitFor();
  // read at one moment: the others go on working
  const line = await page.evaluate(() => ({ stand: document.querySelector('.bilanz-zahl').textContent, plus: [...document.querySelectorAll('.zeit-plus')].map((e) => e.textContent) }));
  const sum = line.plus.reduce((a, p) => a + (p.startsWith('+') ? parseInt(p.slice(1), 10) : 0), 0);
  ok(line.plus.length === 5 && sum === parseInt(line.stand, 10) && sum > 0, `bilanz ${persona}: the shares add up to the number on top (${line.plus.join(' ')} = ${line.stand})`);
  const size = await page.locator('.bilanz-von').textContent();
  ok(/[\d,]+\s(k?m) Straßen · [\d,]+\s(ha|km²)$/.test(size), `bilanz ${persona}: how many streets and how much ground (${size})`);
  {
    // the Läufe on the map: it keeps the upper half, with the houses of every Lauf in the colour of its point; a tap leaves one alone
    const { byColour, settles } = laufColours(page);
    const same = (seen) => seen.map !== '{}' && seen.map === seen.points;
    await page.getByRole('button', { name: 'Läufe auf der Karte' }).click();
    await page.locator('.sheet.open .zeitleiste').waitFor();
    await page.waitForTimeout(1200);
    const [there, seen] = await settles(same);
    ok(there && Object.keys(JSON.parse(seen.map)).length > 2, `bilanz ${persona}: on the map every Lauf has as many houses in its colour as it settled (${JSON.stringify(seen)})`);
    let [more, seenMore] = [seen, seen];
    for (let i = 0; i < 120 && more.points === seen.points; i++) { await page.waitForTimeout(150); more = await byColour(); }
    const [goesOn] = await settles((s) => { seenMore = s; return same(s); });
    ok(more.points !== seen.points && goesOn, `bilanz ${persona}: a house somebody marks now takes the colour of the Lauf under way (${seenMore.map}, ${seenMore.points})`);
    const inView = await page.evaluate(() => {
      const m = window.__fmMap;
      const ys = m.getSource('fm-areas').serialize().data.features.find((f) => f.properties.key === 'nordstadt').geometry.coordinates[0].map((p) => m.project(p).y);
      return [Math.min(...ys), document.querySelector('.sheet.open').getBoundingClientRect().top - Math.max(...ys)].map(Math.round);
    });
    ok(Math.min(...inView) >= 0, `bilanz ${persona}: the whole Gebiet stands over the timeline (${inView})`);
    const covered = await page.evaluate(() => {
      const m = window.__fmMap;
      const all = ['dots', 'houses'].flatMap((s) => window.__field.all(s)).filter((h) => h.l != null).map(({ geometry: g }) => m.project(g.type === 'Point' ? g.coordinates : g.coordinates[0][0]));
      return [all.length, all.filter((p) => document.elementFromPoint(p.x, p.y)?.tagName !== 'CANVAS').length];
    });
    ok(covered[0] > 0 && covered[1] === 0, `bilanz ${persona}: no button lies over a house of the Gebiet (${covered[1]} of ${covered[0]})`);
    const last = page.locator('.zeitleiste button.zeit').last();
    await last.click();
    const [alone] = await settles((s) => Object.keys(JSON.parse(s.map)).length === 1);
    ok(alone && await last.getAttribute('aria-pressed') === 'true', `bilanz ${persona}: a tapped Lauf has its houses alone`);
    await last.click();
    ok((await settles(same))[0], `bilanz ${persona}: tapped again, the others are back`);
    await page.locator('.sheet.open').getByRole('button', { name: 'Zurück' }).click();
    await page.locator('.shell ~ .page .zeitleiste').waitFor();
    ok((await settles((s) => s.told === 0))[0] && (await byColour()).told === 0, `bilanz ${persona}: back in the timeline, the map shows the statuses again`);
    await page.getByRole('button', { name: 'Läufe auf der Karte' }).click();
    ok((await settles(same))[0], `bilanz ${persona}: and once more on the map`);
    await page.locator('.sheet.open').getByRole('button', { name: 'Schließen' }).click();
    ok((await settles((s) => s.told === 0))[0], `bilanz ${persona}: closed, it leaves no colour behind`);
    await feed();
    await page.locator('.bilanz .list-item', { hasText: 'Nordstadt' }).click();
    await page.locator('.zeit-plus').first().waitFor();
  }
  await page.locator('.zeit').nth(1).click();
  ok(await page.locator('.lauf-sheet').waitFor({ timeout: 4000 }).then(() => true, () => false), `bilanz ${persona}: a point opens its Lauf`);
  if (lead) {
    // the arrow goes back the way one came
    const back = page.locator(':is(.sheet.open, .shell ~ .page)').getByRole('button', { name: 'Zurück' });
    await back.click();
    ok(await page.locator('.zeitleiste').waitFor({ timeout: 4000 }).then(() => true, () => false), 'bilanz: back from the Lauf is its timeline');
    await back.click();
    ok(await page.locator('.bilanz .list-item', { hasText: 'Nordstadt' }).waitFor({ timeout: 4000 }).then(() => true, () => false), 'bilanz: back from the timeline is the feed');
    await page.locator('.bilanz .list-item', { hasText: 'Nordstadt' }).click();
    await page.locator('.zeit').nth(1).click();
    await page.locator('.lauf-sheet').waitFor();
  }
  const when = await page.locator('.lauf-sheet .body').first().textContent();
  ok(/\d+\.\d+\., \d\d:\d\d bis /.test(when), `bilanz ${persona}: a Lauf of another day says its day (${when})`);
  if (!lead) {
    // another Gruppe's: how far it is and its Läufe, not who did what, and nothing that keeps loading
    await home(page);
    await feed();
    await page.locator('.bilanz .list-item', { hasText: 'Südviertel' }).click();
    await page.locator('.zeit').first().waitFor();
    ok(await page.evaluate(() => { const bar = document.querySelector('.bilanz-leiste'); return Math.abs(bar.firstElementChild.offsetWidth / bar.offsetWidth * 100 - parseInt(document.querySelector('.bilanz-zahl').textContent, 10)) < 2; }), "bilanz: another Gruppe's bar is as long as its number says");
    ok(/^\d+ %$/.test(await page.locator('.bilanz-zahl').textContent()) && await page.locator('.zeit').count() === 2 && await page.locator('.zeit-plus').count() === 0, "bilanz: another Gruppe's Gebiet says how far it is and when its Läufe were, and no shares");
    ok(await page.getByRole('button', { name: 'Läufe auf der Karte' }).count() === 0, "bilanz: and offers no map of them");
    await page.locator('.zeit').first().click();
    await page.locator('.lauf-sheet').waitFor();
    ok(!/Wer hat wie viel|Wird geladen/.test(await page.locator('.lauf-sheet').textContent()), "bilanz: the page of another Gruppe's Lauf does not wait for marks that never come");
  }
  if (lead) {
    await home(page);
    await feed();
    await page.locator('.bilanz').getByRole('button', { name: 'Auswertung' }).click();
    const [file] = await Promise.all([page.waitForEvent('download'), page.getByRole('button', { name: 'CSV speichern' }).click()]);
    const table = await readFile(await file.path(), 'utf8');
    const lines = table.trim().split('\r\n');
    ok(file.suggestedFilename() === 'laeufe-verteilen.csv' && lines.length === 7 && lines.every((l) => l.split(';').length === 10), `bilanz: the table has a line for each of the six Läufe (${file.suggestedFilename()}, ${lines.length} lines)`);
    // collecting: somebody forgot to end a Lauf, and later the whole Gebiet was said to be done
    await page.locator('.bilanz').getByRole('radio', { name: 'Einsammeln' }).click();
    await page.locator('.bilanz > .muted, .bilanz p.muted').getByText('1 vergessener Lauf ohne Zeit').waitFor({ timeout: 4000 }).catch(() => {});
    ok(await page.locator('.bilanz > .muted, .bilanz p.muted').getByText('1 vergessener Lauf ohne Zeit').isVisible(), 'bilanz: a forgotten Lauf is named and its time left out');
    await home(page);
    await feed();
    await page.locator('.bilanz').getByRole('radio', { name: 'Einsammeln' }).click();
    const ost = page.locator('.bilanz .list-item', { hasText: 'Ost 2' });
    await ost.waitFor();
    const row = await ost.textContent();
    ok(/als Ganzes fertig gemeldet/.test(row) && /100 %/.test(row), `bilanz: what was said to be done as a whole is done (${row})`);
    await ost.click();
    await page.locator('.zeit-plus').first().waitFor();
    const points = await page.locator('.zeit').allTextContents();
    ok(points.length === 2 && /als Ganzes fertig gemeldet.*\+100 %/.test(points[0]) && /nicht beendet/.test(points[1]), `bilanz: its timeline says both (${points.join(' | ')})`);
    // every other place says the same, such as its own page
    await home(page);
    await tile(page, 'Gebiete');
    await page.locator('.page .list-item', { hasText: 'Ost 2' }).first().click();
    await page.locator('.gebiet-sheet').waitFor();
    // (its houses may still be put together)
    await page.locator('.gebiet-sheet .title.tabular', { hasText: /^100 %$/ }).waitFor({ timeout: 8000 }).catch(() => {});
    const whole = await page.locator('.gebiet-sheet .title.tabular').textContent();
    ok(/^100 %$/.test(whole), `bilanz: the page of a Gebiet said to be done as a whole says 100 % (${whole})`);
  }
  ok(errors.length === 0, `bilanz ${persona}: no errors: ${errors.join(' | ')}`);
  await context.close();
}
// while marking, on a phone: the bench lies under the timeline, so the map above it is only looked at, whatever tool is in the hand
{
  // (so tall that the sheet of a house leaves some of the map to tap on)
  const { context, page, errors } = await open(420, 1180, 'Mitglied');
  await work(page);
  const onMap = async () => {
    await page.locator('.bench').getByRole('button', { name: /^Nordstadt, / }).click();
    await page.locator('.page .list-item', { hasText: 'Verlauf' }).click();
    await page.getByRole('button', { name: 'Läufe auf der Karte' }).click();
    await page.locator('.sheet.open .zeitleiste').waitFor();
    await page.waitForTimeout(1300);
  };
  const houses = () => page.evaluate(() => {
    const m = window.__fmMap;
    const all = ['dots', 'houses'].flatMap((s) => window.__field.all(s)).map(({ geometry: g }) => m.project(g.type === 'Point' ? g.coordinates : g.coordinates[0][0]));
    return all.filter((p) => document.elementFromPoint(p.x, p.y)?.tagName === 'CANVAS').map((p) => [p.x, p.y]);
  });
  // nothing of one's own to take back: only what this device marked can be
  const untouched = () => page.locator('.bench').getByRole('button', { name: 'Zurück', exact: true }).isDisabled();
  await onMap();
  await page.mouse.click(...(await houses())[0]);
  ok(await page.locator('.sheet.open').getByText(/^Jetzt: /).waitFor({ timeout: 4000 }).then(() => true, () => false), 'bilanz marking: a tap on a coloured house opens it');
  // the next one while the sheet of the first is open
  const first = await page.locator('.sheet.open h2').first().textContent();
  await page.waitForTimeout(600);
  await page.mouse.click(...(await houses()).at(-1));
  ok(await page.waitForFunction((was) => document.querySelector('.sheet.open h2')?.textContent !== was, first, { timeout: 4000 }).then(() => true, () => false), `bilanz marking: and so does the next, over the sheet of the first (${first})`);
  await home(page);
  ok(await untouched(), 'bilanz marking: neither the first nor the second tapped house was marked');
  await page.locator('.bench-tool').click();
  await page.getByRole('radio', { name: 'Wischen' }).click();
  await onMap();
  const centre = () => page.evaluate(() => window.__fmMap.getCenter().toArray());
  const [from, [x, y]] = [await centre(), (await houses())[0]];
  await page.mouse.move(x, y);
  await page.mouse.down();
  // (long enough for the tool to take it, if it were in the hand)
  await page.waitForTimeout(350);
  for (let i = 1; i <= 8; i++) await page.mouse.move(x + i * 8, y + i * 4);
  await page.mouse.up();
  await page.waitForTimeout(600);
  const to = await centre();
  ok(Math.hypot(to[0] - from[0], to[1] - from[1]) > 1e-5, `bilanz marking: with Wischen in the hand a stroke moves the map (${from} to ${to})`);
  await home(page);
  ok(await untouched(), 'bilanz marking: and the stroke marked nothing');
  ok(await page.locator('.bench').getByRole('button', { name: 'Werkzeug: Wischen' }).count() === 1, 'bilanz marking: and back at the bench the tool is still in the hand');
  ok(errors.length === 0, `bilanz marking: no errors: ${errors.join(' | ')}`);
  await context.close();
}

// the same on a desktop: the feed and beside it the timeline of one Gebiet, which a click changes; the map shows the Gebiet
{
  const { context, page, errors } = await open(1280, 800, 'Leitung der Aktion');
  const beside = page.locator('.bilanz-daneben');
  // how far a Gebiet lies inside what is free of the map: from the rail, the sheet, the top and the bottom, in pixels
  const room = (key) => page.evaluate((key) => {
    const m = window.__fmMap;
    const ring = m.getSource('fm-areas').serialize().data.features.find((f) => f.properties.key === key).geometry.coordinates[0].map((p) => m.project(p));
    const [xs, ys] = [ring.map((p) => p.x), ring.map((p) => p.y)];
    const edge = (sel) => document.querySelector(sel).getBoundingClientRect();
    return [Math.min(...xs) - edge('.rail-nav').right, edge('.sheet.open').left - Math.max(...xs), Math.min(...ys), innerHeight - Math.max(...ys)].map(Math.round);
  }, key);
  // what the map was told of them: how far, and which one is chosen
  const told = () => page.evaluate(() => Object.fromEntries(window.__fmMap.getSource('fm-areas').serialize().data.features.map((f) => [f.properties.key, window.__fmMap.getFeatureState({ source: 'fm-areas', id: f.properties.key })])));
  const chosen = () => page.locator('.bilanz .list-item[aria-current="true"] .list-headline').allTextContents();
  const row = (name) => page.locator('.bilanz .list-item', { hasText: name });
  const feed = async () => {
    const search = page.locator('.top .searchbar input');
    await search.click();
    await search.fill('Fortschritt');
    await page.locator('.hits .list-item', { hasText: 'Fortschritt' }).first().click();
    await beside.waitFor();
  };
  await feed();
  const first = await beside.locator('h3').first().textContent();
  ok((await chosen()).join() === first && first === 'Nordstadt', `bilanz desktop: the Gebiet somebody is out in stands beside the feed (${first})`);
  ok(await page.locator('.panel').count() === 0, 'bilanz desktop: the list makes room');
  await page.waitForTimeout(1200);
  const [before, notYet, other] = [await room('nordstadt'), await room('suedviertel'), 'Südviertel'];
  await row(other).click();
  await beside.locator('h3', { hasText: other }).waitFor();
  await beside.locator('.zeit').first().waitFor();
  await page.waitForTimeout(1200);
  const after = await room('suedviertel');
  ok((await chosen()).join() === other && await page.locator('.bilanz .list-item').count() === 4, `bilanz desktop: a click changes the Gebiet beside the feed, which stays (${other})`);
  ok(Math.min(...before) >= 0 && Math.min(...notYet) < 0 && Math.min(...after) >= 0, `bilanz desktop: the map shows the whole of each where it is free (${before}, then ${notYet} to ${after})`);
  const chosenThere = Object.entries(await told()).filter(([, s]) => s.chosen).map(([key]) => key);
  ok(chosenThere.join() === 'suedviertel', `bilanz desktop: and marks the chosen one (${chosenThere})`);
  const free = await page.evaluate(() => { const [sheet, top] = ['.sheet.open', '.top'].map((s) => document.querySelector(s).getBoundingClientRect()); return sheet.left - top.right; });
  ok(free >= 0, `bilanz desktop: the search stays free (${free} px)`);
  // by day the Lauf that was tapped is marked, and only the timeline beside it says how many houses
  const day = page.locator('.bilanz').getByRole('button', { name: 'Nach Tag' });
  await day.click();
  await row('Nordstadt').nth(1).click();
  await beside.locator('h3', { hasText: 'Nordstadt' }).waitFor();
  ok(await page.locator('.bilanz .list-item[aria-current="true"]').count() === 1 && await row('Nordstadt').nth(1).getAttribute('aria-current') === 'true', 'bilanz desktop: by day the one Lauf that was tapped is marked');
  ok(!/fertig/.test(await page.locator('.bilanz-tage').textContent()), 'bilanz desktop: one Lauf has one number of houses');
  await day.click();
  await row(other).click();
  await beside.locator('h3', { hasText: other }).waitFor();
  // the Läufe in a colour each: on the map as many houses have the colour of a point as its Lauf settled, and pointed at it has them alone
  const colours = page.locator('.bilanz').getByRole('button', { name: 'Läufe auf der Karte' });
  const { byColour, settles } = laufColours(page);
  ok((await byColour()).told === 0 && await colours.getAttribute('aria-pressed') === 'false', 'bilanz desktop: the map shows the statuses at first');
  await colours.click();
  {
    const [same, seen] = await settles((s) => s.map !== '{}' && s.map === s.points);
    ok(same && Object.keys(JSON.parse(seen.map)).length > 1, `bilanz desktop: every Lauf has as many houses in its colour as it settled (${JSON.stringify(seen)})`);
    await beside.locator('button.zeit').last().hover();
    const [alone, only] = await settles((s) => Object.keys(JSON.parse(s.map)).length === 1);
    const first = await beside.locator('button.zeit').last().locator('.zeit-punkt').getAttribute('style');
    ok(alone && first.includes(`--lauf-${Object.keys(JSON.parse(only.map))[0]})`), `bilanz desktop: pointed at, a Lauf has its houses alone (${only.map}, ${first})`);
    await page.locator('.bilanz-zahl').first().hover();
    const [all] = await settles((s) => s.map !== '{}' && s.map === s.points);
    ok(all, 'bilanz desktop: and then the others are back');
    await row('Nordstadt').click();
    await beside.locator('h3', { hasText: 'Nordstadt' }).waitFor();
    await page.waitForTimeout(1200);
    const [next, there] = await settles((s) => s.map !== '{}' && s.map === s.points);
    ok(next, `bilanz desktop: the next Gebiet has its own (${JSON.stringify(there)})`);
    await colours.click();
    ok((await settles((s) => s.told === 0))[0], 'bilanz desktop: switched off, the statuses are back');
  }
  await row(other).click();
  await beside.locator('h3', { hasText: other }).waitFor();
  // collecting: the map says how far each is in that task, as the feed does, and nothing of a Gebiet that has nothing to do with it
  await page.locator('.bilanz').getByRole('radio', { name: 'Einsammeln' }).click();
  await page.waitForTimeout(500);
  const there = await told();
  const nord = await row('Nordstadt').locator('.ring').textContent();
  ok(String(there.nordstadt.p) === nord.trim(), `bilanz desktop: the map follows the task (${there.nordstadt.p} and ${nord})`);
  await page.locator('.bilanz').getByRole('radio', { name: 'Verteilen' }).click();
  await beside.locator('h3', { hasText: other }).waitFor();
  await page.waitForTimeout(500);
  const handedOut = await told();
  ok(handedOut['ost-2'].p == null && handedOut.nordstadt.p > 0, `bilanz desktop: and says nothing of a Gebiet the task has nothing to do with (${handedOut['ost-2'].p}, ${handedOut.nordstadt.p})`);
  await beside.locator('button.zeit').first().click();
  await page.locator('.lauf-sheet').waitFor();
  ok(Object.values(await told()).every((s) => !s.chosen), 'bilanz desktop: with the feed gone the map marks nothing any more');
  ok(await page.locator('.panel').count() === 0, 'bilanz desktop: the list stays away while a Lauf from the feed is open');
  await page.locator('.sheet.open').getByRole('button', { name: 'Zurück' }).click();
  await beside.waitFor();
  ok((await chosen()).join() === other, 'bilanz desktop: back from the Lauf the same Gebiet stands beside the feed');
  for (const before of ['open', 'closed']) {
    await page.locator('.rail-nav').getByRole('button', { name: 'Gebiete' }).click();
    const there = await page.locator('.panel').waitFor({ timeout: 4000 }).then(() => true, () => false);
    ok(there && await page.locator('.sheet.open').count() === 0, `bilanz desktop: the rail goes to the list, which was ${before}, and the feed closes`);
    if (before === 'open') {
      await page.locator('.panel').getByRole('button', { name: 'Liste schließen' }).click();
      await feed();
    }
  }
  await feed();
  const search = page.locator('.top .searchbar input');
  await search.click();
  await search.fill('Gebiete');
  await page.locator('.hits .list-item', { hasText: 'Gebiete' }).first().click();
  ok(await page.locator('.panel').waitFor({ timeout: 4000 }).then(() => true, () => false), 'bilanz desktop: the search goes to the list too');
  // who works in a Gebiet sees that one first, and its shares stay when the work is done
  await page.locator('.panel .list-item', { hasText: 'Nordstadt' }).click();
  await page.locator('.sheet.open').getByRole('button', { name: 'Hier verteilen' }).click();
  await page.locator('.bench').waitFor();
  await feed();
  await beside.locator('.zeit-plus').first().waitFor();
  ok((await chosen()).join() === 'Nordstadt', 'bilanz desktop: the Gebiet one works in stands beside the feed');
  {
    // its houses stay on the map: they go to the colours and back to their statuses
    const drawn = () => page.evaluate(() => window.__fmMap.queryRenderedFeatures({ layers: ['houses-fill', 'dots'] }).length);
    await colours.click();
    ok((await settles((s) => s.map !== '{}' && s.map === s.points))[0], 'bilanz desktop: the Gebiet one works in takes the colours too');
    await colours.click();
    ok((await settles((s) => s.told === 0))[0] && await drawn() > 0, 'bilanz desktop: and its houses go back to their statuses');
  }
  await row('Südviertel').click();
  await beside.locator('h3', { hasText: 'Südviertel' }).waitFor();
  await beside.locator('button.zeit').first().click();
  await page.locator('.lauf-sheet').waitFor();
  await page.locator('.sheet.open').getByRole('button', { name: 'Zurück' }).click();
  await beside.waitFor();
  ok((await chosen()).join() === 'Südviertel', 'bilanz desktop: what was chosen while working comes back from its Lauf');
  await row('Nordstadt').click();
  await beside.locator('h3', { hasText: 'Nordstadt' }).waitFor();
  await beside.locator('.zeit-plus').first().waitFor();
  await page.locator('.bench').getByRole('button', { name: 'Fertig' }).click();
  await page.locator('.bench').waitFor({ state: 'detached' });
  await page.waitForTimeout(1000);
  ok(await beside.locator('.zeit-plus').count() === 5, `bilanz desktop: the shares stay after the work there (${await beside.textContent()})`);
  ok(errors.length === 0, `bilanz desktop: no errors: ${errors.join(' | ')}`);
  await context.close();
}

// the frame of the places (docs/ARCHITEKTUR.md §5c): what lies under an open one, and where the keyboard goes
{
  const { context, page, errors } = await open(390, 700, 'Leitung der Aktion', false, { alone: true });
  const at = (x, y) => page.evaluate(([x, y]) => { const e = document.elementFromPoint(x, y); return e?.closest('.page-back') ? 'back' : e?.closest('.acts') ? 'acts' : e?.closest('.list-item, .list-heading') ? 'line' : e?.closest('.map') ? 'map' : e?.className; }, [x, y]);
  const focused = () => page.evaluate(() => { const e = document.activeElement; return e.closest('.shell ~ .page') ? 'page' : e.closest('.under .page') ? `list ${e.textContent}` : e.className || e.tagName; });
  await tile(page, 'Gebiete');
  await page.locator('.under .page').waitFor();
  await page.waitForTimeout(400);
  ok(await page.evaluate(() => document.querySelector('.shell').inert), 'frame: under a list the map cannot be reached');
  // between back and the actions no line can be hit that nobody sees; the strip there still belongs to what scrolls
  const back = await rect(page, '.page-back');
  const beside = await at(back.x + back.w + 16, back.y + back.h / 2);
  ok(beside === 'page-scroll', `frame: beside the buttons no hidden line takes the tap (${beside})`);
  // from the list into a Gebiet and back: the keyboard is in the page, then on the line it came from
  await page.locator('.page .list-item', { hasText: 'Nordstadt' }).focus();
  await page.keyboard.press('Enter');
  await page.waitForTimeout(400);
  ok(await focused() === 'page', `frame: an open place has the keyboard (${await focused()})`);
  await page.keyboard.press('Escape');
  await page.waitForTimeout(400);
  ok((await focused()).includes('Nordstadt'), `frame: back in the list it is on the line it came from (${await focused()})`);
  // a question over a page: Escape answers it and nothing else
  await page.getByRole('button', { name: 'Neue Gruppe' }).click();
  await page.locator('.dialog.open').waitFor();
  await page.waitForTimeout(200);
  await page.keyboard.press('Escape');
  await page.waitForTimeout(300);
  ok(await page.locator('.dialog.open').count() === 0 && await page.locator('.under .page').count() === 1, 'frame: Escape closes the dialog, the page stays');
  ok(await page.evaluate(() => document.activeElement.textContent.includes('Neue Gruppe') || document.activeElement.getAttribute('aria-label') === 'Neue Gruppe'), `frame: and the keyboard is on the button again (${await focused()})`);
  // answered with a button, an Escape right after it is for the page already
  await page.getByRole('button', { name: 'Neue Gruppe' }).click();
  await page.waitForTimeout(300);
  // the keyboard of a phone changes the window while one types: what is typed stays
  const typed = page.locator('.dialog.open input').first();
  await typed.fill('Flur');
  await page.setViewportSize({ width: 390, height: 500 });
  await page.waitForTimeout(300);
  ok(await typed.inputValue().catch(() => null) === 'Flur', 'frame: half a name stays when the window gets another height');
  await page.setViewportSize({ width: 390, height: 844 });
  await page.evaluate(async () => {
    const dialog = document.querySelector('.dialog.open');
    [...dialog.querySelectorAll('button')].find((b) => b.textContent.includes('Abbrechen')).click();
    await new Promise((r) => setTimeout(r));
    dialog.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
  });
  await page.waitForTimeout(300);
  ok(await page.locator('.page').count() === 0, 'frame: an Escape right after an answered question goes to the page');
  // the menu: Escape and the way back from a page and from a list lead the keyboard to its button; nothing slides out behind a page
  await page.keyboard.press('Escape');
  const onMenu = () => page.evaluate(() => !!document.activeElement?.matches('.menu-btn'));
  await menu(page);
  await page.locator('.tile', { hasText: 'Hilfe' }).focus();
  await page.keyboard.press('Escape');
  await page.waitForTimeout(300);
  ok(await onMenu(), `frame: Escape in the menu leaves the keyboard on its button (${await focused()})`);
  for (const [name, where] of [['Hilfe', '.shell ~ .page'], ['Gebiete', '.under .page']]) {
    await menu(page);
    await page.locator('.tile', { hasText: name }).focus();
    await page.keyboard.press('Enter');
    await page.locator(where).waitFor();
    await page.waitForTimeout(200);
    await page.locator(where).locator('.page-back').click();
    await page.waitForTimeout(100);
    ok(await page.locator('.sheet').count() === 0, `frame: no empty sheet slides out behind ${name}`);
    await page.waitForTimeout(300);
    ok(await onMenu(), `frame: back from ${name} the keyboard is on the button of the menu (${await focused()})`);
  }
  // a word about something that went well does not lie on the tiles
  await menu(page);
  await page.evaluate(() => { const n = document.querySelector('.note'); n.classList.add('open'); n.textContent = 'Umbenannt'; });
  await page.waitForTimeout(500);
  ok(!meets(await rect(page, '.note'), await rect(page, '.menu-tiles')), 'frame: a note does not cover the tiles');
  await page.evaluate(() => document.querySelector('.note').classList.remove('open'));
  // a place starts at its top, however far down the one before was; back is where one left it
  await page.keyboard.press('Escape');
  await page.waitForTimeout(300);
  await tile(page, 'Einstellungen');
  await page.locator('.shell ~ .page').waitFor();
  // a page goes to its top and takes the focus in the frame after it opened: scrolling before that is lost
  await page.waitForFunction(() => document.activeElement?.matches('.shell ~ .page'));
  // so low that the next place can be scrolled too
  await page.setViewportSize({ width: 390, height: 480 });
  const down = () => page.evaluate(() => Math.round(document.querySelector('.shell ~ .page .page-scroll').scrollTop));
  await page.evaluate(() => { document.querySelector('.shell ~ .page .page-scroll').scrollTop = 300; });
  // the window changes with the keyboard and the address bar of a phone: what is open stays as it is
  await page.evaluate(() => { document.querySelector('.shell ~ .page').dataset.same = '1'; });
  await page.setViewportSize({ width: 390, height: 500 });
  await page.waitForTimeout(300);
  ok(await page.locator('.shell ~ .page[data-same]').count() === 1 && await down() === 300, `frame: a page stays as it is when the window gets another height (${await down()} px)`);
  const left = await down();
  await page.locator('.shell ~ .page').getByRole('button', { name: /^Diagnose/ }).evaluate((el) => el.click());
  await page.waitForTimeout(400);
  ok(left > 100 && await down() === 0 && await focused() === 'page', `frame: the next place starts at its top (${await down()} px, left at ${left})`);
  await page.keyboard.press('Escape');
  await page.waitForTimeout(400);
  ok(await down() === left, `frame: back is where one left it (${await down()} of ${left} px)`);
  ok(errors.length === 0, `frame: no errors: ${errors.join(' | ')}`);
  await context.close();
}
{
  // on a desktop the list stays: looking at one after the other is no way, one step closes; what a page leads to is one
  const { context, page, errors } = await open(1280, 800, 'Leitung der Aktion');
  if (!await page.locator('.panel').count()) await page.locator('.rail-nav').getByRole('button', { name: 'Gebiete' }).click();
  for (const name of ['Nordstadt', 'Südviertel']) {
    await page.locator('.panel .list-item', { hasText: name }).first().click();
    await page.waitForTimeout(200);
  }
  ok(await page.locator('.sheet.open').getByRole('button', { name: 'Zurück' }).count() === 0, 'frame: from line to line there is no way back');
  await page.locator('.sheet.open').getByRole('button', { name: 'Hinweise' }).click();
  await page.waitForTimeout(300);
  ok(await page.locator('.sheet.open').getByRole('button', { name: 'Zurück' }).count() === 1, 'frame: from a Gebiet to its notes there is one');
  await page.keyboard.press('Escape');
  await page.waitForTimeout(300);
  await page.keyboard.press('Escape');
  await page.waitForTimeout(500);
  ok(await page.locator('.sheet.open').count() === 0, 'frame: and then it closes');
  ok(errors.length === 0, `frame desktop: no errors: ${errors.join(' | ')}`);
  await context.close();
}

// 29. another colour scheme while working: the map gets a new style, and the houses are on it again in their colours
{
  const { context, page, errors } = await open(390, 844, 'Mitglied');
  await work(page);
  const seen = () => page.evaluate(() => Object.fromEntries(['houses', 'dots', 'streets'].flatMap((s) => window.__field.all(s).map((f) => [`${s} ${f.key}`, f.s]))));
  await page.waitForFunction(() => ['houses', 'dots'].some((s) => window.__field.all(s).some((f) => f.s)));
  await page.waitForTimeout(500);
  const before = await seen();
  // (the others of the try-out go on marking: what was marked stays, more may come)
  const there = (now) => Object.keys(now).length === Object.keys(before).length && Object.entries(before).every(([k, s]) => k in now && (!s || now[k] === s));
  for (const scheme of ['dark', 'light']) {
    await page.emulateMedia({ colorScheme: scheme });
    await page.waitForFunction((d) => document.documentElement.dataset.theme === d, scheme);
    let now = {};
    for (let i = 0; i < 40 && !there(now); i++) { await page.waitForTimeout(100); now = await seen(); }
    ok(there(now), `colour scheme: ${scheme}, and every house and street is there in its colour (${Object.keys(now).length} of ${Object.keys(before).length})`);
  }
  ok(errors.length === 0, `colour scheme: no errors: ${errors.join(' | ')}`);
  await context.close();
}

// 30. the background thread dies while the map is waiting for its tiles: what was drawn comes back by itself
{
  const { context, page, errors } = await open(390, 844, 'Mitglied');
  await work(page);
  // every tile in view is there, and houses are in them
  const drawn = () => page.evaluate(() => (window.__fmMap.areTilesLoaded() ? ['houses', 'dots'].reduce((n, s) => n + window.__field.all(s).length, 0) : 0));
  // what was seen, not counted once more: the map goes on loading tiles, and for that moment the count is 0
  const back = async () => { let n = await drawn(); for (let i = 0; i < 60 && !n; i++) { await page.waitForTimeout(100); n = await drawn(); } return n; };
  const thread = () => page.workers().find((w) => w.url().includes('derive-worker'));
  const deaths = {
    'an error nobody caught': () => { setTimeout(() => { throw new Error('gone'); }); },
    'Rust stopped in its work': () => { self.onmessage({ data: { id: -1, kind: 'codes', get rgba() { throw new WebAssembly.RuntimeError('unreachable'); } } }); },
  };
  for (const [name, die] of Object.entries(deaths)) {
    const before = await back(); const old = thread();
    // closer in, tiles nobody asked for before: the thread dies before it answers
    await old.evaluate(() => { const real = self.onmessage; self.onmessage = (e) => (e.data.kind === 'tile' ? undefined : real(e)); });
    await page.evaluate(() => { const m = window.__fmMap; m.jumpTo({ zoom: Math.floor(m.getZoom()) + 1.2 }); });
    await page.waitForTimeout(200);
    await old.evaluate((f) => { (0, eval)(`(${f})`)(); }, die.toString()).catch(() => {});
    await page.waitForFunction((n) => (JSON.parse(window.__fmDiag()).counters['engine.lost'] ?? 0) >= n, Object.keys(deaths).indexOf(name) + 1, { timeout: 5000 }).catch(() => {});
    await page.waitForTimeout(300);
    const now = await back();
    ok(before > 0 && now > 0 && thread() !== old, `lost: ${name}, and the houses are there again (${now}, before ${before})`);
  }
  // and one that was only being opened when it died is opened after all
  const old = thread();
  await page.getByRole('button', { name: 'Fertig' }).click();
  await page.locator('.bench').waitFor({ state: 'detached' });
  await old.evaluate(() => { const real = self.onmessage; self.onmessage = (e) => (e.data.kind === 'ground' ? setTimeout(() => { throw new Error('gone'); }) : real(e)); });
  await tile(page, 'Gebiete');
  await page.locator('.page .list-item:has-text("Am Hang")').click();
  await page.getByRole('button', { name: /Hier verteilen|Häuser ansehen/ }).first().click();
  await page.waitForSelector('.bench');
  ok(await back() > 0 && thread() !== old, 'lost: a Gebiet that was only being opened opens all the same');
  ok(errors.length === 0, `lost: no errors: ${errors.join(' | ')}`);
  await context.close();
}

// 31. „Grün wächst“: how far every Gebiet is, by the green of its area and a sign. In the city of a hundred Gebiete, where nobody else works:
//     the numbers are those of the list, no sign covers another, nothing is sent while nothing happens, and a mark moves one Gebiet only
{
  const { context, page, errors } = await open(1280, 900, 'Leitung der Aktion', false, { city: true });
  await page.waitForFunction(() => window.__fmMap.getLayer('signs') && window.__fmMap.getFeatureState({ source: 'fm-areas', id: 'stadt-0' }).p !== undefined);
  const seen = await page.evaluate(() => {
    const m = window.__fmMap;
    const rows = Object.fromEntries([...document.querySelectorAll('.panel .list-item')].map((r) => [r.querySelector('.list-headline').textContent, Number(r.textContent.match(/(\d+) % fertig/)?.[1])]));
    const signs = Object.fromEntries(m.getSource('fm-signs').serialize().data.features.map((f) => [f.properties.key, [f.properties.name, f.properties.share].join(' ')]));
    return Array.from({ length: 100 }, (_, n) => ({ list: rows[`Stadt ${n + 1}`], green: m.getFeatureState({ source: 'fm-areas', id: `stadt-${n}` }).p, sign: signs[`stadt-${n}`] }));
  });
  ok(seen.every((g, n) => g.list === g.green && g.sign === `Stadt ${n + 1} ${g.list} %`) && new Set(seen.map((g) => g.list)).size > 5, `green: all 100 Gebiete have the percent of the list as green and sign (${seen.filter((g) => g.list === g.green).length})`);
  // the signs on screen at three distances: none covers another, and there are some
  const box = await page.evaluate(() => {
    const at = window.__fmMap.getSource('fm-areas').serialize().data.features.flatMap((f) => f.geometry.coordinates[0]);
    const mid = (i) => (Math.min(...at.map((p) => p[i])) + Math.max(...at.map((p) => p[i]))) / 2;
    return [mid(0), mid(1)];
  });
  const counts = {};
  const sizes = [];
  for (const zoom of [10.5, 11, 12, 13]) {
    await page.evaluate(([center, zoom]) => window.__fmMap.jumpTo({ center, zoom }), [box, zoom]);
    await page.waitForTimeout(500);
    const signs = await page.evaluate(() => {
      const m = window.__fmMap; const c = m.getCanvas().getBoundingClientRect(); const pen = new OffscreenCanvas(1, 1).getContext('2d');
      const wide = Object.fromEntries(m.getSource('fm-areas').serialize().data.features.map((f) => { const xs = f.geometry.coordinates[0].map((p) => m.project(p).x); return [f.properties.key, Math.max(...xs) - Math.min(...xs)]; }));
      return [...new Map(m.queryRenderedFeatures({ layers: ['signs'] }).map((f) => [f.properties.key, f])).values()].map((f) => {
        const p = m.project(f.geometry.coordinates); const size = f.layer.layout['text-size']; pen.font = `bold ${size}px sans-serif`;
        const lines = f.layer.layout['text-field'].sections.map((s) => s.text).join('').split('\n');
        return { x: p.x, y: p.y, size, named: lines.length > 1, wide: wide[f.properties.key], w: Math.max(...lines.map((l) => pen.measureText(l).width)), h: size * lines.length, on: p.x > 0 && p.x < c.width && p.y > 0 && p.y < c.height };
      });
    });
    const covered = signs.filter((a, i) => signs.some((b, k) => k > i && Math.abs(a.x - b.x) < (a.w + b.w) / 2 && Math.abs(a.y - b.y) < (a.h + b.h) / 2)).length;
    ok(covered === 0, `green: at zoom ${zoom} no sign covers another (${signs.length} signs, ${covered} covered)`);
    counts[zoom] = signs.length;
    const [names, tight] = [signs.filter((s) => s.named), signs.filter((s) => s.named && s.w * 1.2 > s.wide)];
    ok(zoom < 13 ? names.length === 0 : names.length === signs.length && tight.length === 0, `green: at zoom ${zoom} a name stands only where it leaves clear room (${names.length} names, ${tight.length} tight)`);
    if (signs.length) sizes.push(signs[0].size);
  }
  ok(counts[10.5] === 0 && counts[11] >= 20 && counts[12] >= 45, `green: too far out the green alone, then the signs (${JSON.stringify(counts)})`);
  ok(sizes.length === 3 && sizes[0] < sizes[1] && sizes[1] < sizes[2], `green: the words grow with the map (${sizes.map((s) => s.toFixed(1)).join(', ')} px)`);
  await page.evaluate((center) => window.__fmMap.jumpTo({ center, zoom: 11.7 }), box);
  await shot(page, 'green-1280');
  await page.waitForTimeout(600);

  // everything the map is told from here on
  await page.evaluate(() => {
    const m = window.__fmMap; const told = window.__told = { data: [], one: [], state: [], frames: 0 };
    for (const id of ['fm-areas', 'fm-signs']) {
      const s = m.getSource(id); const [all, one] = [s.setData, s.updateData];
      s.setData = function (...a) { told.data.push(id); return all.apply(this, a); };
      s.updateData = function (d) { told.one.push(...d.update.map((u) => `${id} ${u.id}`)); return one.call(this, d); };
    }
    const state = m.setFeatureState;
    m.setFeatureState = function (f, v) { if (f.source !== 'fm-field') told.state.push([f.source, f.id, v]); return state.call(this, f, v); };
    m.on('render', () => { told.frames++; });
  });
  const told = () => page.evaluate(() => { const t = structuredClone(window.__told); Object.assign(window.__told, { data: [], one: [], state: [], frames: 0 }); return t; });
  await page.waitForTimeout(3500);
  const idle = await told();
  ok(!idle.data.length && !idle.one.length && !idle.state.length && idle.frames === 0, `green: untouched for 3.5 s the map is told nothing and draws nothing (${JSON.stringify(idle)})`);

  // open a Gebiet: the two sources are told which, nothing is put on the map anew; close in its green and sign make way for its houses
  await page.evaluate(() => { const m = window.__fmMap; m.jumpTo({ center: m.getSource('fm-signs').serialize().data.features.find((f) => f.properties.key === 'stadt-45').geometry.coordinates, zoom: 14 }); });
  await page.waitForTimeout(400);
  const [x, y] = await page.evaluate(() => { const m = window.__fmMap; const c = m.getCanvas().getBoundingClientRect(); const p = m.project(m.getCenter()); return [c.x + p.x + 6, c.y + p.y + 30]; });
  await page.mouse.click(x, y);
  await page.getByRole('button', { name: /Hier verteilen|Häuser ansehen/ }).first().click();
  await page.waitForFunction(() => window.__field.all('dots').length > 0, null, { timeout: 30000 });
  await page.waitForTimeout(1200);
  const opened = await told();
  ok(!opened.data.length && !opened.one.length && opened.state.every(([, id, v]) => id === 'stadt-45' && v.on === true) && opened.state.length === 2, `green: opening a Gebiet only says which (${JSON.stringify({ ...opened, frames: 0 })})`);
  const strength = await page.evaluate(() => Object.fromEntries(window.__fmMap.queryRenderedFeatures({ layers: ['areas-fill'] }).map((f) => [f.properties.key, f.layer.paint['fill-opacity']])));
  ok(strength['stadt-45'] < 0.1 && strength['stadt-44'] > 0.1, `green: the green of the opened Gebiet makes way for its houses (${strength['stadt-45']}, beside it ${strength['stadt-44']})`);
  // is the sign to be seen? how much of the place where it stands is the dark of its letters
  const letters = async (key) => {
    const [px, py] = await page.evaluate((key) => { const m = window.__fmMap; const c = m.getCanvas().getBoundingClientRect(); const p = m.project(m.getSource('fm-signs').serialize().data.features.find((f) => f.properties.key === key).geometry.coordinates); return [c.x + p.x, c.y + p.y]; }, key);
    const png = (await page.screenshot({ clip: { x: px - 16, y: py - 8, width: 32, height: 16 } })).toString('base64');
    return page.evaluate(async (png) => {
      const image = await createImageBitmap(new Blob([Uint8Array.from(atob(png), (c) => c.charCodeAt(0))])); const g = new OffscreenCanvas(image.width, image.height).getContext('2d');
      g.drawImage(image, 0, 0); const d = g.getImageData(0, 0, image.width, image.height).data; let n = 0;
      for (let i = 0; i < d.length; i += 4) n += d[i] < 90 && d[i + 1] < 90 && d[i + 2] < 90;
      return Math.round((n / (d.length / 4)) * 100);
    }, png);
  };
  const signs = [await letters('stadt-45'), await letters('stadt-55')];
  ok(signs[0] < 1 && signs[1] > 4, `green: and so does its sign (letters where it stands: ${signs[0]} %, on the next one ${signs[1]} %)`);

  // a loop of the lasso around many houses: that Gebiet alone, its sign alone
  const was = await page.evaluate(() => window.__fmMap.getFeatureState({ source: 'fm-areas', id: 'stadt-45' }).p);
  await page.keyboard.press('l');
  const [mx, my] = await page.evaluate(() => { const c = window.__fmMap.getCanvas().getBoundingClientRect(); return [c.x + c.width / 2, c.y + c.height / 2]; });
  const loop = Array.from({ length: 24 }, (_, i) => [mx + 70 * Math.cos((i / 23) * 2 * Math.PI), my + 70 * Math.sin((i / 23) * 2 * Math.PI)]);
  await page.mouse.move(...loop[0]);
  await page.mouse.down();
  await page.waitForTimeout(260);
  for (const p of loop.slice(1)) await page.mouse.move(...p);
  await page.mouse.up();
  await page.waitForFunction((p) => window.__fmMap.getFeatureState({ source: 'fm-areas', id: 'stadt-45' }).p > p, was, { timeout: 8000 }).catch(() => {});
  await page.waitForTimeout(2500);
  const marked = await told();
  const now = await page.evaluate(() => { const m = window.__fmMap; return { p: m.getFeatureState({ source: 'fm-areas', id: 'stadt-45' }).p, sign: m.getSource('fm-signs').serialize().data.features.find((f) => f.properties.key === 'stadt-45').properties.share }; });
  ok(now.p > was && now.sign === `${now.p} %`, `green: marks make it greener and its sign says so (${was} -> ${JSON.stringify(now)})`);
  ok(!marked.data.length && marked.one.length === 1 && marked.one[0] === 'fm-signs stadt-45' && marked.state.length === 1 && marked.state[0][1] === 'stadt-45', `green: many marks at once tell the map of one Gebiet, once (${JSON.stringify({ ...marked, frames: 0 })})`);

  // another colour scheme: everything is there again
  const before = await page.evaluate(() => window.__fmMap.getPaintProperty('signs', 'text-color'));
  await page.emulateMedia({ colorScheme: 'dark' });
  const back = await page.waitForFunction(([p, before]) => {
    const m = window.__fmMap; const { p: percent, on } = m.getSource('fm-areas') ? m.getFeatureState({ source: 'fm-areas', id: 'stadt-45' }) : {};
    if (percent !== p || !on || !m.getLayer('signs') || m.getPaintProperty('signs', 'text-color') === before) return false;
    return m.getSource('fm-signs').serialize().data.features.some((f) => f.properties.key === 'stadt-45' && f.properties.share === `${p} %`);
  }, [now.p, before], { timeout: 8000 }).then(() => true, () => false);
  ok(back, 'green: in the other colour scheme every Gebiet has its green again, and its sign in the colours of that scheme');
  ok(errors.length === 0, `green: no errors: ${errors.join(' | ')}`);
  await context.close();
}

// 32. how far the others are is no secret: a member has the number of every Gebiet, also of another Gruppe's
{
  const { context, page, errors } = await open(360, 740, 'Mitglied');
  const of = () => page.evaluate(() => Object.fromEntries(window.__fmMap.getSource('fm-signs').serialize().data.features.map((f) => [f.properties.key, [f.properties.share, window.__fmMap.getFeatureState({ source: 'fm-areas', id: f.properties.key }).p]])));
  const all = await of();
  ok(/^\d+ %$/.test(all.nordstadt[0]) && all.nordstadt[1] > 0, `green: the own Gruppe has its number (${all.nordstadt})`);
  ok(/^\d+ %$/.test(all.suedviertel[0]) && all.suedviertel[1] !== null, `green: so has another Gruppe (${all.suedviertel})`);
  ok(errors.length === 0, `green, member: no errors: ${errors.join(' | ')}`);
  await context.close();
}

// 33. a collecting area says how far it is until it is collected in parts: from then on they say it, and it keeps nothing of its green
{
  const { context, page, errors } = await open(1280, 900, 'Leitung der Aktion');
  const [x, y] = await page.evaluate(() => {
    const m = window.__fmMap; const all = m.getSource('fm-areas').serialize().data.features.flatMap((f) => f.geometry.coordinates[0]);
    const [w, e, s] = [Math.min(...all.map((p) => p[0])), Math.max(...all.map((p) => p[0])), Math.min(...all.map((p) => p[1]))];
    m.jumpTo({ center: [(w + e) / 2, s], zoom: 15 });
    const c = m.getCanvas().getBoundingClientRect();
    return [c.x + c.width / 2, c.y + c.height / 2 + 30];
  });
  const draw = async (at, side, name) => {
    await page.waitForSelector('.bench .bench-count');
    for (const [dx, dy] of [[0, 0], [side, 0], [side, side], [0, side]]) { await page.mouse.click(at[0] + dx, at[1] + dy); await page.waitForTimeout(150); }
    await page.getByRole('button', { name: 'Fertig', exact: true }).click();
    await page.getByLabel('Name des Gebiets').fill(name);
  };
  // what the map holds of a Gebiet: its percent, and whether it has a sign
  const of = (name) => page.evaluate((name) => {
    const m = window.__fmMap; const f = m.getSource('fm-areas').serialize().data.features.map((f) => f.properties.key).find((k) => k.startsWith(name));
    return f && { p: m.getFeatureState({ source: 'fm-areas', id: f }).p ?? null, sign: m.getSource('fm-signs').serialize().data.features.some((s) => s.properties.key === f) };
  }, name);
  const until = async (name, fits) => { let is; for (let i = 0; i < 80 && !fits(is = await of(name)); i++) await page.waitForTimeout(100); return is; };
  await drawNew(page);
  await draw([x, y], 200, 'Sammelwest');
  await page.getByRole('radio', { name: 'Abholen' }).click();
  await page.getByRole('button', { name: 'Speichern' }).click();
  const whole = await until('sammelwest', (g) => g?.p !== null && g?.p !== undefined);
  ok(whole?.p === 0 && whole.sign, `green: a collecting area without parts says how far it is (${JSON.stringify(whole)})`);
  await page.getByRole('button', { name: 'Fertig', exact: true }).click();
  await page.locator('.bench').waitFor({ state: 'detached' });
  await page.locator('.list-item', { hasText: 'Sammelwest' }).first().click();
  await page.getByRole('button', { name: 'Teilgebiet zeichnen' }).click();
  await page.waitForTimeout(800);
  const at = await page.evaluate(() => {
    const m = window.__fmMap; const f = m.getSource('fm-areas').serialize().data.features.find((f) => f.properties.key.startsWith('sammelwest'));
    const c = m.getCanvas().getBoundingClientRect(); const ps = f.geometry.coordinates[0].map((p) => m.project(p));
    return [c.x + (Math.min(...ps.map((p) => p.x)) + Math.max(...ps.map((p) => p.x))) / 2 - 30, c.y + (Math.min(...ps.map((p) => p.y)) + Math.max(...ps.map((p) => p.y))) / 2 - 30];
  });
  await draw(at, 60, 'Teilwest');
  await page.getByRole('button', { name: 'Speichern' }).click();
  const part = await until('teilwest', (g) => g?.sign);
  const main = await of('sammelwest');
  ok(part?.sign && main.p === null && !main.sign, `green: collected in parts, it has neither green nor sign left (${JSON.stringify(main)}, its part ${JSON.stringify(part)})`);
  // a Gebiet that is gone from this device takes its green and sign along, and the one around it says its own again
  await page.getByRole('button', { name: 'Fertig', exact: true }).click();
  await page.locator('.bench').waitFor({ state: 'detached' });
  await page.getByRole('searchbox', { name: 'Suchen oder Befehl' }).fill('Teilwest');
  await page.locator('.hits').getByRole('button', { name: /^Teilwest/ }).first().click();
  await page.locator('ul[aria-label="Verwalten"]').getByRole('button', { name: 'Löschen' }).click();
  await page.locator('.dialog.open').getByRole('button', { name: 'Löschen' }).click();
  const back = await until('sammelwest', (g) => g?.sign);
  const left = await page.evaluate((key) => window.__fmMap.getSource('fm-signs').serialize().data.features.some((f) => f.properties.key.startsWith(key)), 'teilwest');
  ok(await of('teilwest') === undefined && !left && back?.sign && back.p === 0, `green: a Gebiet that is gone leaves no sign (${left}, the one around it ${JSON.stringify(back)})`);
  ok(errors.length === 0, `green, parts: no errors: ${errors.join(' | ')}`);
  await context.close();
}

// 34. the search knows the Gebiete as they are (FEATURES.md N1), with nothing else going on that would bring it up to date: its addresses
//     are there with the first text put in, and go with a Gebiet that is renamed or deleted
{
  const { context, page, errors } = await open(1280, 800, 'Leitung der Aktion', false, { alone: true });
  const search = page.getByRole('searchbox', { name: 'Suchen oder Befehl' });
  const found = async (text) => {
    await search.click();
    await search.fill(text);
    await page.waitForTimeout(400);
    return page.locator('.hits .list-item').allTextContents();
  };
  await search.click();
  await page.waitForFunction(() => { const e = JSON.parse(window.__fmDiag()).probes.engine; return e.gebiete_held >= 7 && e.being_made === 0; }, null, { timeout: 30000 });
  await page.waitForTimeout(1000);
  const first = await found('Mühlenweg');
  ok(first.length === 5 && first.every((r) => r.includes('Mühlenweg')), `search: addresses with the first text put in (${first.length})`);
  const inSouth = await found('Südviertel 1');
  ok(inSouth.length > 1 && inSouth.every((r) => r.includes('Südviertel')), `search: addresses by the name of their Gebiet (${inSouth.slice(0, 3).join(' | ')})`);
  const manage = async (gebiet, what) => {
    await found(gebiet);
    await page.locator('.hits').getByRole('button', { name: new RegExp(`^${gebiet}`) }).first().click();
    await page.locator('ul[aria-label="Verwalten"]').getByRole('button', { name: what }).click();
    await page.locator('.dialog.open').waitFor();
  };
  await manage('Südviertel', 'Umbenennen');
  await page.locator('.dialog.open input').fill('Zuckerdorf');
  await page.locator('.dialog.open').getByRole('button', { name: 'Speichern' }).click();
  await page.waitForTimeout(500);
  ok((await found('Südviertel 1')).length === 0 && (await found('Zuckerdorf 1')).length > 1, 'search: a renamed Gebiet is found by its new name only');
  await manage('Zuckerdorf', 'Löschen');
  await page.locator('.dialog.open').getByRole('button', { name: 'Löschen' }).click();
  await page.waitForTimeout(500);
  const gone = await found('Zuckerdorf 1');
  ok(gone.length === 0, `search: no address of a deleted Gebiet (${gone.slice(0, 3).join(' | ')})`);
  ok(errors.length === 0, `search: no errors: ${errors.join(' | ')}`);
  await context.close();
}

// 35. the houses of all Gebiete (FEATURES.md N9): the eye shows them where the map is near enough, each with its own marks, and only what is
//     on the screen is asked for; it stays on until it is switched off
{
  const { context, page, errors } = await open(390, 844, 'Leitung der Aktion', false, { alone: true, city: true });
  /** The Gebiete whose houses are in the tiles, each with how many of its houses are done. */
  const shown = () => page.evaluate(() => {
    const m = window.__fmMap; const out = {};
    for (const kind of ['houses', 'dots']) for (const f of m.querySourceFeatures('fm-field', { sourceLayer: kind })) {
      const g = (out[Math.floor(f.id / 2 ** 20)] ??= {});
      g[f.id] = m.getFeatureState({ source: 'fm-field', sourceLayer: kind, id: f.id }).s ?? f.properties.s ?? 0;
    }
    return Object.fromEntries(Object.entries(out).map(([g, all]) => [g, Object.values(all).filter((s) => s === 1).length]));
  });
  const until = async (fits) => { let is; for (let i = 0; i < 100 && !fits(is = await shown()); i++) await page.waitForTimeout(100); return is; };
  const many = (is) => Object.keys(is).length;
  const engine = () => page.evaluate(() => JSON.parse(window.__fmDiag()).probes.engine.gebiete_held);
  const seen = () => page.evaluate(() => Array.from({ length: 100 }, (_, i) => `stadt-${i + 1}`).filter((id) => window.__fmMap.getFeatureState({ source: 'fm-areas', id }).seen).length);
  const near = (zoom) => page.evaluate((zoom) => { window.__fmMap.jumpTo({ zoom }); }, zoom);
  const eye = (on) => page.getByRole('button', { name: on ? 'Häuser aller Gebiete zeigen' : 'Häuser aller Gebiete ausblenden' });

  await near(15.5);
  await page.waitForTimeout(800);
  ok(many(await shown()) === 0 && await engine() === 0, 'all houses: none until asked for, and none loaded');
  await near(11);
  await page.waitForTimeout(300);
  await eye(true).click();
  await page.locator('.note.open', { hasText: 'näher heran' }).waitFor();
  await page.waitForTimeout(500);
  ok(await engine() === 0 && await seen() === 0, 'all houses: from afar the whole city stays with its green, and nothing is loaded');
  await near(15.5);
  const first = await until((is) => many(is) >= 4);
  ok(many(first) >= 4 && await engine() < 20, `all houses: those of every Gebiet on the screen, and of no other (${many(first)} shown, ${await engine()} loaded)`);
  ok(await seen() >= many(first), `all houses: their green and signs make way for them (${await seen()})`);
  // (the city rolls its marks anew at every start: how many are in view is luck, that more than one Gebiet shows its own is not)
  const marked = (is) => Object.values(is).filter((n) => n > 0).length;
  ok(marked(first) >= 2 && new Set(Object.values(first)).size > 1, `all houses: each in the colours of its own marks (${Object.values(first)})`);

  // work in one of them: the others stay, and a mark counts in the one
  const [x, y] = await page.evaluate(() => { const c = window.__fmMap.getCanvas().getBoundingClientRect(); return [c.x + c.width / 2 - 40, c.y + c.height / 2 + 60]; });
  await page.mouse.click(x, y);
  await page.getByRole('button', { name: /Hier verteilen|Häuser ansehen/ }).first().click();
  await page.waitForSelector('.bench');
  await near(16.5);
  await page.waitForTimeout(1200);
  const before = await until((is) => many(is) >= 2);
  const open_ = await page.evaluate(() => {
    const m = window.__fmMap; const c = m.getCanvas().getBoundingClientRect(); const on = Array.from({ length: 100 }, (_, i) => `stadt-${i + 1}`).find((id) => m.getFeatureState({ source: 'fm-areas', id }).on);
    const ring = m.getSource('fm-areas').serialize().data.features.find((f) => f.properties.key === on).geometry.coordinates[0]; const xs = ring.map((p) => p[0]); const ys = ring.map((p) => p[1]);
    for (const f of window.__field.all('houses')) {
      const r = f.geometry.coordinates[0]; const at = [(r[0][0] + r[2][0]) / 2, (r[0][1] + r[2][1]) / 2]; const p = m.project(at);
      const inside = at[0] > Math.min(...xs) && at[0] < Math.max(...xs) && at[1] > Math.min(...ys) && at[1] < Math.max(...ys);
      if (!f.s && inside && document.elementFromPoint(c.x + p.x, c.y + p.y) === m.getCanvas()) return [c.x + p.x, c.y + p.y];
    }
    return null;
  });
  await page.evaluate(() => { window.__made = 0; const s = window.__fmMap.getSource('fm-field'); const real = s.setTiles; s.setTiles = function (...a) { window.__made += 1; return real.apply(this, a); }; });
  await page.mouse.click(...open_);
  const after = await until((is) => Object.keys(is).some((g) => is[g] === before[g] + 1));
  const moved = Object.keys(after).filter((g) => after[g] !== before[g]);
  ok(many(before) >= 2 && moved.length === 1 && await page.evaluate(() => window.__made) === 0, `all houses: a mark colours one house in one Gebiet, and no tile is made anew (${JSON.stringify(before)} -> ${JSON.stringify(after)})`);

  // out of the Gebiet: its houses stay like those of the others
  await page.getByRole('button', { name: 'Fertig', exact: true }).click();
  await page.locator('.bench').waitFor({ state: 'detached' });
  await page.waitForTimeout(600);
  ok(many(await shown()) >= 2 && (await shown())[moved[0]] === after[moved[0]], 'all houses: done in the Gebiet, its houses stay with their marks');
  await eye(false).click();
  ok(many(await until((is) => many(is) === 0)) === 0 && await seen() === 0, 'all houses: switched off, the green is back');
  const open2 = await page.evaluate(() => JSON.parse(window.__fmDiag()).probes);
  // (those of the last three Gebiete worked in stay, for going on without the network)
  ok(Number(/"sheets_open":(\d+)/.exec(JSON.stringify(open2))[1]) <= 3, `all houses: and the marks of all the others are let go`);
  await eye(true).click();
  ok(many(await until((is) => many(is) >= 2)) >= 2 && (await shown())[moved[0]] === after[moved[0]], 'all houses: on again, with the marks of now');
  await page.reload();
  await page.waitForSelector('#splash', { state: 'detached' });
  await page.getByText('Leitung der Aktion', { exact: true }).first().click();
  await eye(false).waitFor();
  ok(await eye(false).getAttribute('aria-pressed') === 'true', 'all houses: it is still on after a restart');

  // another colour scheme makes the map anew: everything comes back, each house with its mark
  await page.waitForFunction(() => window.__fmMap?.getSource('fm-field'));
  // (over the Gebiet that is furthest: the marks are rolled anew at every start, and two beside each other can both have none)
  const furthest = await page.waitForFunction(() => {
    const m = window.__fmMap; if (!m.getSource('fm-areas') || !m.getSource('fm-signs')) return null;
    const signs = m.getSource('fm-signs').serialize().data.features.map((f) => ({ at: f.geometry.coordinates, p: m.getFeatureState({ source: 'fm-areas', id: f.properties.key }).p }));
    return signs.length === 100 && signs.every((s) => s.p !== undefined) ? signs.sort((a, b) => b.p - a.p)[0].at : null;
  }).then((h) => h.jsonValue());
  await page.evaluate((center) => window.__fmMap.jumpTo({ center, zoom: 15.5 }), furthest);
  // (they come a few at a time: all are there when every Gebiet that is shown has its houses, and a second later still the same)
  let light = {}; let last = '';
  for (let i = 0; i < 20 && (many(light) < 2 || many(light) !== await seen() || JSON.stringify(light) !== last); i++) {
    last = JSON.stringify(light);
    await page.waitForTimeout(1000);
    light = await shown();
  }
  const colour = () => page.evaluate(() => { const m = window.__fmMap; return m.getLayer('houses-fill') ? JSON.stringify(m.getPaintProperty('houses-fill', 'fill-color')) : ''; });
  const day = await colour();
  await page.emulateMedia({ colorScheme: 'dark' });
  let night = day;
  for (let i = 0; i < 80 && (!night || night === day); i++) { await page.waitForTimeout(100); night = await colour(); }
  const dark = await until((is) => JSON.stringify(is) === JSON.stringify(light));
  ok(many(light) >= 2 && marked(light) >= 1 && night && night !== day && JSON.stringify(dark) === JSON.stringify(light), `all houses: in the dark the same houses with the same marks (${JSON.stringify(light)} -> ${JSON.stringify(dark)})`);
  ok(errors.length === 0, `all houses: no errors: ${errors.join(' | ')}`);
  await context.close();
}
{
  // few Gebiete, all of them on the screen, but from where the map draws no house: that is said, and nothing is loaded
  const { context, page, errors } = await open(390, 844, 'Leitung der Aktion', false, { alone: true });
  await page.evaluate(() => { window.__fmMap.jumpTo({ zoom: 11.5 }); });
  await page.waitForTimeout(500);
  await page.getByRole('button', { name: 'Häuser aller Gebiete zeigen' }).click();
  await page.locator('.note.open', { hasText: 'näher heran' }).waitFor();
  const held = () => page.evaluate(() => JSON.parse(window.__fmDiag()).probes.engine.gebiete_held);
  await page.waitForTimeout(500);
  const far = await held();
  await page.evaluate(() => { window.__fmMap.jumpTo({ zoom: 15.4 }); });
  await page.waitForFunction(() => window.__fmMap.querySourceFeatures('fm-field', { sourceLayer: 'dots' }).length > 20, null, { timeout: 15000 });
  ok(far === 0 && await held() > 0, `all houses: few Gebiete from afar: nothing is loaded until the map is near (${far}, ${await held()})`);
  ok(errors.length === 0, `all houses, few: no errors: ${errors.join(' | ')}`);
  await context.close();
}

// 36. the settings and the page of the Aktion: black and contrast change the colours and stay, black only while it is dark; the width of the
//     stroke is the one of the bench; another language makes every screen anew without losing the place or the marks; on the page of the Aktion a
//     change waits for "Speichern", says which Läufe end with it, and a window that ends before it begins cannot be saved.
{
  const { context, page, errors } = await open(360, 740, 'Leitung der Aktion', true);
  const token = (name) => page.evaluate((n) => getComputedStyle(document.documentElement).getPropertyValue(n).trim(), name);
  // (by the button itself: its name changes with the language below)
  const go = async (name) => {
    await page.locator('.menu-btn').click();
    await page.locator('.tile', { hasText: name }).click();
  };
  const settings = () => go('Einstellungen');
  const toggle = (name) => page.getByRole('switch', { name });
  const button = (name) => page.getByRole('button', { name, exact: true });
  await settings();
  const before = { ground: await token('--surface'), line: await token('--outline-variant') };
  await toggle('OLED-Schwarz').click();
  await toggle('Mehr Kontrast').click();
  ok(before.ground !== '#000000' && await token('--surface') === '#000000', `einstellungen: black (${before.ground} → ${await token('--surface')})`);
  ok(await token('--outline-variant') !== before.line, `einstellungen: stronger lines (${before.line} → ${await token('--outline-variant')})`);
  ok(await page.evaluate(() => document.querySelector('meta[name="theme-color"]').content) === '#000000', 'einstellungen: the bar of the browser is black too');
  await page.getByRole('radio', { name: 'Hell' }).click();
  await toggle('OLED-Schwarz').waitFor({ state: 'detached' });
  ok(await token('--surface') !== '#000000' && await toggle('Mehr Kontrast').getAttribute('aria-checked') === 'true', 'einstellungen: light is light, contrast stays');
  await page.getByRole('radio', { name: 'Dunkel' }).click();
  await page.getByRole('radio', { name: 'Breit' }).click();
  ok(await page.evaluate(() => localStorage.getItem('fm-marking')) === 'w,1,0', 'einstellungen: the width of the stroke, as the bench keeps it');
  // the language: the page stays open where it was, a second map does not stay behind
  const gone = await page.evaluate(() => { window.__oldMap = window.__fmMap; return !!window.__oldMap; });
  await page.getByRole('radio', { name: 'English' }).click();
  await page.getByRole('heading', { name: 'Settings' }).waitFor();
  await page.waitForFunction(() => window.__fmMap !== window.__oldMap && document.querySelectorAll('.map canvas').length === 1);
  await page.waitForTimeout(300);
  const [at, focused] = await page.evaluate(() => [Math.round(document.querySelector('#sprache')?.getBoundingClientRect().bottom), document.activeElement?.textContent]);
  ok(gone && at > 0 && at < 740 - 80 && focused === 'English' && await page.evaluate(() => document.documentElement.lang) === 'en', `language: English at once, the person still at the choice, clear of the buttons (${at}, ${focused})`);
  ok(await page.evaluate(() => window.__oldMap._removed === true), 'language: the map before gave its graphics back');
  await page.reload();
  await page.waitForSelector('#splash', { state: 'detached' });
  ok(await token('--surface') === '#000000' && await token('--outline-variant') !== before.line, 'einstellungen: black and contrast after a reload');
  await page.getByText('Leitung der Aktion', { exact: true }).first().click();
  await page.waitForFunction(() => window.__fmMap && document.querySelector('.map canvas'));
  await go('Settings');
  ok(await page.getByRole('heading', { name: 'Settings' }).isVisible(), 'language: kept on the device');
  await page.getByRole('radio', { name: 'Deutsch' }).click();
  await page.getByRole('heading', { name: 'Einstellungen' }).waitFor();
  await shot(page, 'einstellungen');

  // the page of the Aktion: a tile on a phone, no row in the settings any more
  ok(await button('Aktion').count() === 0, 'einstellungen: on a phone the Aktion is a tile, not a row here');
  await button('Zurück').click();
  // what the tile of the Läufe says, for the end of this block
  const laeufe = async () => {
    await page.locator('.menu-btn').click();
    await page.locator('.menu-tiles.open').waitFor();
    const value = (await page.locator('.tile', { hasText: 'Läufe' }).locator('.tile-value').allTextContents()).join();
    await page.locator('.menu-btn').click();
    await page.locator('.menu-tiles.open').waitFor({ state: 'detached' });
    return value;
  };
  const under = await laeufe();
  ok(under === '1 läuft', `aktion: one Lauf is under way before (${under})`);
  await go('Aktion');
  const deliver = page.getByRole('radiogroup', { name: 'Verteilen' });
  const from = page.getByLabel('Anfang');
  const to = page.getByLabel('Ende', { exact: true });
  ok(await deliver.getByRole('radio', { name: 'Läuft' }).getAttribute('aria-checked') === 'true' && await button('Speichern').count() === 0, 'aktion: both tasks run, nothing to save');
  await deliver.getByRole('radio', { name: 'Beendet' }).click();
  const said = await page.locator('.page .banner').textContent();
  ok(said === '1 Lauf endet beim Speichern', `aktion: says which Läufe end with it (${said})`);
  await deliver.getByRole('radio', { name: 'Läuft' }).click();
  ok(await page.locator('.page .banner').count() === 0 && await button('Speichern').count() === 0, 'aktion: back as it was, nothing to save');
  await from.fill('2026-12-29');
  await to.fill('2026-12-10');
  ok(await page.getByText('Das Ende liegt vor dem Anfang').isVisible() && await button('Speichern').isDisabled(), 'aktion: an end before the start cannot be saved');
  // one single day is a window
  await to.fill('2026-12-29');
  await page.getByRole('radiogroup', { name: 'Einsammeln' }).getByRole('radio', { name: 'Geplant' }).click();
  await shot(page, 'aktion');
  await button('Speichern').click();
  await button('Speichern').waitFor({ state: 'detached' });
  await button('Zurück').click();
  await go('Aktion');
  const kept = [await from.inputValue(), await to.inputValue(), await page.getByRole('radiogroup', { name: 'Einsammeln' }).getByRole('radio', { name: 'Geplant' }).getAttribute('aria-checked')];
  ok(kept.join() === '2026-12-29,2026-12-29,true', `aktion: saved (${kept.join()})`);
  await to.fill('');
  await button('Speichern').click();
  await button('Speichern').waitFor({ state: 'detached' });
  ok(await to.inputValue() === '' && await from.inputValue() === '2026-12-29', 'aktion: a day taken out again');
  // closed: nobody is out any more
  await deliver.getByRole('radio', { name: 'Beendet' }).click();
  await button('Speichern').click();
  await button('Speichern').waitFor({ state: 'detached' });
  await button('Zurück').click();
  const after = await laeufe();
  ok(!after.includes('läuft'), `aktion: with the task its Läufe have ended (${after})`);
  // a desktop has no tiles: there the settings lead to it
  await page.setViewportSize({ width: 1280, height: 800 });
  await page.locator('.rail-nav').getByRole('button', { name: 'Einstellungen' }).click();
  await button('Aktion').click();
  await deliver.waitFor();
  ok(true, 'aktion: on a desktop the way there is in the settings');
  ok(errors.length === 0, `einstellungen, aktion: no errors: ${errors.join(' | ')}`);
  await context.close();
}

// 37. another language while at work: the screens are made anew, but the map shows what it showed, the tool and the Strecke begun are still
//     there, the panel asked for by ?diag=1 does not come back, and a language there is none of does not undo the chosen one
{
  const { context, page, errors } = await open(390, 844, 'Mitglied', false, { alone: true });
  await work(page);
  await page.keyboard.press('s');
  await page.evaluate(() => window.__fmMap.jumpTo({ zoom: 17.2, bearing: 25 }));
  await page.waitForTimeout(700);
  const house = await page.evaluate(() => {
    const m = window.__fmMap; const c = m.getCanvas().getBoundingClientRect();
    for (const f of m.queryRenderedFeatures({ layers: ['houses-fill'] })) {
      const r = f.geometry.coordinates[0].map((p) => m.project(p));
      const x = r.reduce((a, p) => a + p.x, 0) / r.length, y = r.reduce((a, p) => a + p.y, 0) / r.length;
      if (x > 80 && x < c.width - 100 && y > 250 && y < c.height - 300) return [c.x + x, c.y + y];
    }
    return null;
  });
  await page.mouse.click(house[0], house[1]);
  await page.locator('.walk-set').waitFor();
  const shown = () => page.evaluate(() => { const m = window.__fmMap, c = m.getCenter(); return [c.lng.toFixed(5), c.lat.toFixed(5), m.getZoom().toFixed(2), m.getBearing().toFixed(0)].join(); });
  const [view, begun] = [await shown(), await page.locator('.walk-count').textContent()];
  await page.getByRole('searchbox', { name: 'Suchen oder Befehl' }).click();
  await page.locator('.hits').getByRole('button', { name: 'Einstellungen' }).click();
  for (const [language, title] of [['English', 'Settings'], ['Deutsch', 'Einstellungen']]) {
    await page.evaluate(() => { window.__oldMap = window.__fmMap; });
    await page.getByRole('radio', { name: language }).click();
    await page.getByRole('heading', { name: title }).waitFor();
    await page.waitForFunction(() => window.__fmMap !== window.__oldMap && window.__fmMap.loaded());
  }
  await page.locator('.page-back').click();
  await page.locator('.walk-set').waitFor({ timeout: 5000 }).catch(() => {});
  await page.waitForTimeout(1200);
  ok(await shown() === view, `language: the map shows what it showed (${view} → ${await shown()})`);
  const after = [await tool(page), await page.locator('.walk-count').textContent().catch(() => 'no Strecke')];
  ok(after.join() === ['Werkzeug: Strecke', begun].join(), `language: tool and Strecke stay (${after.join()} for ${begun})`);

  await page.goto(`${base}?debug&diag=1`);
  await page.waitForSelector('#splash', { state: 'detached' });
  await page.getByText('Mitglied', { exact: true }).first().click();
  await page.getByRole('heading', { name: 'Diagnose' }).waitFor();
  await page.locator('.page-back').click();
  await page.locator('.menu-btn').click();
  await page.locator('.tile', { hasText: 'Einstellungen' }).click();
  await page.getByRole('radio', { name: 'English' }).click();
  await page.getByRole('heading', { name: 'Settings' }).waitFor();
  await page.waitForTimeout(800);
  const titles = await page.locator('.page-title').allTextContents();
  ok(titles.join() === 'Settings', `language: the panel of ?diag=1 does not come back (${titles.join()})`);
  await page.goto(`${base}?debug&sprache=xx`);
  await page.waitForSelector('#splash', { state: 'detached' });
  const lang = await page.evaluate(() => document.documentElement.lang);
  ok(lang === 'en', `language: one there is none of leaves the chosen one (${lang})`);
  ok(errors.length === 0, `language: no errors: ${errors.join(' | ')}`);
  await context.close();
}

// 38. the words on the Gebiete are drawn as they are meant: from afar the percent alone, from nearer the name over it. And they stay when the
//     server of the letters does not have them: the map draws them itself
{
  const { context, page, errors } = await open(390, 760, 'Leitung der Aktion', true, { alone: true });
  // what the map has drawn, not what it was given
  const words = (zoom) => page.evaluate(async (zoom) => {
    const m = window.__fmMap; const at = m.getSource('fm-signs').serialize().data.features.find((f) => f.properties.key === 'suedviertel');
    m.jumpTo({ center: at.geometry.coordinates, zoom });
    await m.once('idle');
    const drawn = m.queryRenderedFeatures({ layers: ['signs'] }).find((f) => f.properties.key === 'suedviertel');
    return { said: drawn?.layer.layout['text-field'].sections.map((s) => s.text).join(''), name: at.properties.name, share: at.properties.share, named: at.properties.named };
  }, zoom);
  const first = await words(16);
  const [far, near] = [await words(first.named - 0.5), await words(first.named + 0.1)];
  ok(far.said === far.share, `words: from afar the percent alone (${JSON.stringify(far)})`);
  ok(near.said === `${near.name}\n${near.share}` && near.name === 'Südviertel', `words: from nearer the name over it (${JSON.stringify(near)})`);
  let asked = 0;
  await page.route(/openfreemap\.org\/none\//, (r) => { asked++; return r.fulfill({ status: 404, body: '' }); });
  await page.evaluate(() => { const m = window.__fmMap; m.setGlyphs('https://tiles.openfreemap.org/none/{fontstack}/{range}.pbf'); const s = m.getSource('fm-signs'); s.setData(s.serialize().data); });
  for (let i = 0; i < 50 && !asked; i++) await page.waitForTimeout(100);
  const alone = await words(first.named + 0.2);
  ok(asked > 0 && alone.said === near.said, `words: without the letters of the street map they are there all the same (asked ${asked} times, ${JSON.stringify(alone.said)})`);
  ok(errors.length === 0, `words: no errors: ${errors.join(' | ')}`);
  await context.close();
}

// 39. the mouse on a desktop does as the finger does (owner, 2026-12-26): with every tool it moves the map when it moves at once and marks nothing;
//     with Wischen and Lasso it draws once it has rested a moment, shown by the ring, and then the map stays
{
  const { context, page, errors } = await open(1280, 800, 'Mitglied', false, { alone: true });
  await work(page);
  await page.waitForTimeout(600);
  const centre = () => page.evaluate(() => window.__fmMap.getCenter().toArray().join());
  const count = (name) => page.evaluate((name) => JSON.parse(window.__fmDiag()).counters[name] ?? 0, name);
  const seq = () => page.evaluate(() => document.querySelector('.bench-flash')?.dataset.seq ?? null);
  const states = () => page.evaluate(() => JSON.stringify(window.__field.all('houses').concat(window.__field.all('dots')).map((f) => [f.key, f.s ?? null]).sort()));
  // the middle of the map beside the list
  const list = await rect(page, '.panel');
  const [mx, my] = [(list.x + list.w + 1280) / 2, 456];
  const drag = async (dx, dy) => { await page.mouse.move(mx, my); await page.mouse.down(); await page.mouse.move(mx + dx, my + dy, { steps: 8 }); await page.mouse.up(); await page.waitForTimeout(500); };
  for (const [key, name] of [['t', 'Tippen'], ['w', 'Wischen'], ['s', 'Strecke'], ['l', 'Lasso'], ['a', 'Ansehen']]) {
    await page.keyboard.press(key);
    ok((await tool(page)) === `Werkzeug: ${name}`, `mouse: ${name} in the hand`);
    const [was, before] = [await centre(), await states()];
    await drag(60, 40);
    const there = await centre();
    await drag(-60, -40);
    ok(there !== was && await states() === before && await seq() === null, `mouse: ${name}: dragged at once, it moves the map and marks nothing`);
  }
  // (each with a status of its own: a house that has it already is not set again)
  // (counted by the strokes that set something: the number over the bar comes from two houses on, and here it may be one)
  for (const [key, name, status, counter] of [['w', 'Wischen', '2', 'brush'], ['l', 'Lasso', '3', 'lasso']]) {
    await page.keyboard.press(key);
    await page.keyboard.press(status);
    const [was, before, strokes, taps] = [await centre(), await states(), await count(`marking.${counter}`), await count('marking.tap')];
    const loop = Array.from({ length: 30 }, (_, i) => [mx + 110 * Math.cos((i / 29) * 2 * Math.PI), my + 110 * Math.sin((i / 29) * 2 * Math.PI)]);
    await page.mouse.move(...loop[0]);
    await page.mouse.down();
    await page.waitForTimeout(260);
    ok(await page.locator('.map .fm-arm.on').count() === 1, `mouse: ${name}: held still, the ring shows that the tool has it`);
    for (const p of loop.slice(1)) await page.mouse.move(...p);
    await page.mouse.up();
    await page.waitForTimeout(500);
    const [stays, sets, tapped] = [await centre() === was, await count(`marking.${counter}`) - strokes === 1 && await states() !== before, await count('marking.tap') - taps];
    ok(stays && sets && tapped === 0, `mouse: ${name}: then it draws and sets, the map stays (stays ${stays}, sets ${sets}, taps ${tapped})`);
    await drag(50, 30);
    ok(await centre() !== was, `mouse: ${name}: after that it moves the map again`);
  }
  // a closed loop that begins and ends in the Gebiet next door is no tap on that one
  await page.keyboard.press('l');
  const door = await page.evaluate(() => {
    const m = window.__fmMap; const c = m.getCanvas().getBoundingClientRect();
    const ring = m.getSource('fm-areas').serialize().data.features.find((f) => f.properties.key === 'suedviertel').geometry.coordinates[0].map((p) => m.project(p));
    return [c.x + 850, c.y + Math.min(...ring.map((p) => p.y)) + 25];
  });
  const round = Array.from({ length: 30 }, (_, i) => [door[0] + 60 * Math.sin((i / 29) * 2 * Math.PI), door[1] - 60 + 60 * Math.cos((i / 29) * 2 * Math.PI)]);
  await page.mouse.move(...round[0]);
  await page.mouse.down();
  await page.waitForTimeout(260);
  for (const p of round.slice(1)) await page.mouse.move(...p);
  await page.mouse.up();
  await page.waitForTimeout(600);
  await shot(page, 'mouse-next-door');
  ok(await page.locator('.sheet.open').count() === 0, 'mouse: a loop that ends where it began next door does not open that Gebiet');
  await page.mouse.click(...door);
  ok(await page.waitForSelector('.sheet.open', { timeout: 3000 }).then(() => true, () => false), 'mouse: a click there does');
  await page.keyboard.press('Escape');
  await page.waitForTimeout(500);
  // let go outside the map: the stroke is over, and the mouse draws nothing on its way back
  await page.keyboard.press('w');
  await page.keyboard.press('1');
  // (along the row of houses the lasso has just set to another status)
  const row = await page.evaluate(([mx, my]) => {
    const m = window.__fmMap; const c = m.getCanvas().getBoundingClientRect();
    const at = window.__field.all('houses').concat(window.__field.all('dots')).filter((f) => f.s === 3).map((f) => m.project(f.geometry.type === 'Point' ? f.geometry.coordinates : f.geometry.coordinates[0][0])).map((p) => [p.x + c.x, p.y + c.y]);
    return at.sort((a, b) => Math.hypot(a[0] - mx, a[1] - my) - Math.hypot(b[0] - mx, b[1] - my))[0];
  }, [mx, my]);
  await page.mouse.move(...row);
  await page.mouse.down();
  await page.waitForTimeout(260);
  ok(await page.locator('.map .fm-arm.on').count() === 1, 'mouse: beside the row of houses, the tool has it');
  await page.mouse.move(list.x + list.w / 2, row[1], { steps: 10 });
  const [before, strokes] = [await states(), await count('marking.brush')];
  await page.mouse.up();
  await page.waitForTimeout(400);
  const over = await count('marking.brush') - strokes;
  const set = await states();
  await page.mouse.move(...row, { steps: 6 });
  await page.waitForTimeout(300);
  const back = await count('marking.brush') - strokes;
  ok(over === 1 && set !== before && back === 1 && await states() === set && await page.locator('.bench.away').count() === 0, `mouse: let go beside the map, the stroke is over (${over} set, ${back} after the way back)`);
  ok(errors.length === 0, `mouse: no errors: ${errors.join(' | ')}`);
  await context.close();
}

await browser.close();
server.close();
if (failed.length) {
  console.log(`bench flow: ${failed.length} of ${checks} checks failed`);
  process.exit(1);
}
console.log(`bench flow: ${checks} checks passed`);
