// The app open in two tabs of one browser against the real server on workerd (run by scripts/fm-edge-local.sh): only one tab sends, both show
// the same, and nothing is lost when the one that sends is closed, frozen or signed out.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { readField } from './field.mjs';

const { chromium } = createRequire(import.meta.url)('playwright');
const base = process.env.BASE;
const PIECE = JSON.parse(process.env.PIECE);
let checks = 0;
const ok = (c, what) => { checks++; assert.ok(c, what); };
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
async function until(what, test, ms = 15000) {
  const end = Date.now() + ms;
  while (!(await test())) {
    if (Date.now() > end) assert.fail(`timed out waiting for ${what}`);
    await sleep(100);
  }
}

// an Aktion with a Gebiet and its map, over the API
let cookie;
async function call(method, path, { body, raw, key } = {}) {
  const headers = { origin: base, ...(cookie && { cookie }), ...(key && { 'x-setup-key': key }), ...(body && { 'content-type': 'application/json' }) };
  const res = await fetch(base + path, { method, headers, body: raw ?? (body && JSON.stringify(body)) });
  cookie ??= res.headers.get('set-cookie')?.split(';')[0];
  return { status: res.status, json: await res.json().catch(() => null) };
}
const org = (await call('POST', '/v6/organisations', { key: process.env.SETUP_KEY, body: { name: 'Verein Tabs', owner: { handle: 'tabea', display_name: 'Tabea', password: 'correct horse battery' } } })).json.organisation.id;
const aktion = (await call('POST', '/v6/aktionen', { body: { org_id: org, name: 'Herbst' } })).json.aktion.id;
assert.ok([200, 201].includes((await call('PUT', `/v7/pieces/${PIECE.name}`, { raw: readFileSync(process.env.PIECE_FILE) })).status));
const bodies = [
  { t: 'gruppe', gruppe: { id: 'nord', name: 'Nord', color: 0, base_rev: 0 } },
  { t: 'gebiet', gebiet: { id: 'nordstadt', art: 'austeilen', gruppe: 'nord', name: 'Nordstadt', ring: PIECE.ring, base_rev: 0 } },
  { t: 'map-pin', gebiet: 'nordstadt', base_rev: 1, map: { pins: [{ cell: PIECE.cell, name: PIECE.name }], engine: 'e2e', houses: 0 } },
];
const pushed = await call('POST', `/v6/aktionen/${aktion}/push`, { body: { commands: bodies.map((body, i) => ({ cid: `tabs-${i}`, body })) } });
ok(pushed.json.answers.every((a) => a.verdict.t === 'accepted'), 'the Aktion is furnished');

const browser = await chromium.launch();
const context = await browser.newContext({ viewport: { width: 1440, height: 900 } });
await context.addInitScript(readField);
await context.route('https://tiles.openfreemap.org/**', (r) => r.abort());
const errors = [];
let online = true;
/** The houses marked so far: their number on the map, and their key at the server. */
const used = new Map();
/** Out in the Gebiet, from the list: with a new Lauf, or with the one under way. */
async function distribute(page) {
  await page.locator('.panel .list-item:has-text("Nordstadt")').click();
  // (the first one starts the Lauf, the others go along; whoever is out with it already is at work in a new tab, too)
  const start = page.locator('.sheet.open').getByRole('button', { name: 'Lauf starten' });
  const along = page.getByText('Hier verteilen');
  const inIt = page.locator('.sheet.open').getByRole('button', { name: 'Fertig hier' });
  await start.or(along).or(inIt).first().waitFor();
  if (await inIt.count()) return page.locator('.sheet.open').getByRole('button', { name: 'Schließen' }).click();
  if (await along.count()) return along.click();
  await start.click();
  await page.locator('.sheet.open .title-s:has-text("Wer darf mitmachen?")').waitFor();
  await start.click();
}
/** A tab in the Gebiet, ready to mark. `sent`: the marks it sent. */
async function tab(goIn = distribute) {
  const page = await context.newPage();
  const it = { page, sent: [], sockets: new Set() };
  page.on('pageerror', (e) => errors.push(String(e)));
  page.on('console', (m) => { if (/panicked/.test(m.text())) errors.push(m.text()); });
  await page.routeWebSocket(/\/live$/, (ws) => {
    if (!online) return void ws.close();
    const server = ws.connectToServer();
    it.sockets.add(ws);
    ws.onMessage((text) => {
      for (const c of JSON.parse(text).commands ?? JSON.parse(text).msg?.commands ?? []) it.sent.push(...(c.body.marks ?? []));
      server.send(text);
    });
  });
  // (passkeys and the cookie need a name, not an address)
  await page.goto(base.replace('127.0.0.1', 'localhost') + '/?debug');
  await page.waitForSelector('#splash', { state: 'detached' });
  // (the first one signs in, the others are)
  if (!used.size && context.pages().length === 1) {
    await page.getByLabel('Name').fill('tabea');
    await page.getByLabel('Passwort').fill('correct horse battery');
    await page.locator('.start-card .btn.filled').first().click();
  }
  await page.locator('.start .list-item:has-text("Herbst")').click();
  await goIn(page);
  await page.waitForFunction(() => window.__field.all('houses').length > 20, null, { timeout: 20000 });
  return it;
}
const setOnline = async (on, ...tabs) => {
  online = on;
  if (!on) for (const t of tabs) for (const ws of t.sockets) { await ws.close(); t.sockets.delete(ws); }
};
/** Tap a house nobody marked yet. Answers its number on the map. */
async function tap({ page }) {
  const key = await page.evaluate((taken) => {
    const m = window.__fmMap;
    const f = window.__field.all('houses').find((x) => !taken.includes(x.key));
    const r = f.geometry.coordinates[0];
    m.jumpTo({ center: [(r[0][0] + r[2][0]) / 2, (r[0][1] + r[2][1]) / 2], zoom: 18 });
    return f.key;
  }, [...used.values()]);
  await sleep(500);
  const box = await page.locator('.maplibregl-canvas').boundingBox();
  await page.mouse.click(box.x + box.width / 2, box.y + box.height / 2);
  return key;
}
/** Mark a house nobody marked yet. */
async function mark(t) {
  return named(t, await tap(t));
}
/** The key of the house tapped last, as soon as its mark is on the device. */
async function named({ page }, key) {
  // (what was just marked waits on the device for the next beat: in the outbox, or in a note)
  let house;
  await until('the mark on the device', async () => {
    house = [...`${await kept(page, 'out')}${await kept(page, 'note')}`.matchAll(/"(h:[^"]+)"/g)].map((m) => m[1]).find((h) => !used.has(h));
    return house;
  });
  used.set(house, key);
  await shows({ page }, house);
  return house;
}
const shows = ({ page }, house) => page.waitForFunction((k) => window.__field.state('houses', k).s === 1, used.get(house), { timeout: 10000 });
const times = (t, key) => t.sent.filter((m) => m.key === key).length;
const atServer = async (key) => JSON.stringify((await call('GET', `/v6/aktionen/${aktion}/marks?gebiet=nordstadt`)).json).includes(key);
const kept = (page, what) => page.evaluate((w) => Object.keys(localStorage).filter((k) => k.startsWith(`fm7/${w}/`)).map((k) => localStorage.getItem(k)).join(), what);

let first = await tab();
let second = await tab();
const a = await mark(second);
await shows(first, a);
await until('the mark at the server', () => atServer(a));
ok(times(first, a) === 1 && times(second, a) === 0, 'a mark made in the second tab is sent by the first, once');
const b = await mark(first);
await shows(second, b);
await until('the other mark at the server', () => atServer(b));
ok(times(first, b) === 1 && times(second, b) === 0, 'and one made in the first shows in the second');
await until('no note is left lying', async () => (await kept(first.page, 'note')) === '');
ok(true, 'what was handed over is cleared away');

// without a network both keep on working; the first is closed with everything still unsent
await setOnline(false, first, second);
const [c, d] = [await mark(first), await mark(second)];
await shows(second, c);
await shows(first, d);
await until('both in the outbox', async () => { const out = await kept(second.page, 'out'); return out.includes(c) && out.includes(d); });
ok(!(await atServer(c)) && !(await atServer(d)), 'nothing is at the server yet');
await first.page.close();
await setOnline(true);
await until('both marks at the server', async () => (await atServer(c)) && (await atServer(d)), 60000);
ok(times(second, c) === 1 && times(second, d) === 1, 'the tab that is left sends what both did');

// the tab that sends stands still, as when a phone puts it to sleep (Chromium itself never freezes a tab that holds a lock)
first = second;
second = await tab();
const cdp = await context.newCDPSession(first.page);
await cdp.send('Debugger.enable');
await cdp.send('Debugger.pause');
await sleep(1000);
const e = await mark(second);
await until('the mark at the server', () => atServer(e), 30000);
ok(times(second, e) === 1 && times(first, e) === 0, 'a frozen tab is relieved, and the mark is sent by the one the person uses');
await cdp.send('Debugger.disable');
await shows(first, e);
const f = await mark(first);
await until('the mark at the server', () => atServer(f), 30000);
ok(times(first, f) === 0 && times(second, f) === 1, 'once awake it hands its marks over');

// a tab that was relieved may run on before its browser tells it so: it looks who leads before it stores anything
await second.page.evaluate(() => {
  window.wrote = [];
  const set = Storage.prototype.setItem;
  Storage.prototype.setItem = function (k, v) { window.wrote.push([k, v]); return set.call(this, k, v); };
});
await first.page.evaluate(() => localStorage.setItem(Object.keys(localStorage).find((k) => k.startsWith('fm7/who/')), 'somebody'));
const g = await mark(second);
const [where] = await second.page.evaluate((k) => window.wrote.filter(([, v]) => v.includes(k)).map(([name]) => name), g);
ok(where.startsWith('fm7/note/'), `it leaves its mark as a note, not in the outbox of another (${where.split('/')[1]})`);
await until('the mark at the server', () => atServer(g), 30000);
ok(times(first, g) + times(second, g) === 1, 'and it is sent once');

// the tab that leads goes into the background, where a browser lets it run once a minute: the one the person sees sends by itself
const hide = (t, hidden) => t.page.evaluate((h) => { Object.defineProperty(document, 'hidden', { configurable: true, get: () => h }); dispatchEvent(new Event('visibilitychange')); }, hidden);
const leader = () => second.page.evaluate(() => localStorage.getItem(Object.keys(localStorage).find((k) => k.startsWith('fm7/who/'))));
// (which of the two leads after the step before is left open: the one that sent last)
const [front, back] = times(first, g) ? [second, first] : [first, second];
const led = await leader();
await hide(back, true);
await until('the tab in front to lead', async () => (await leader()) !== led);
const j = await mark(front);
await until('the mark at the server', () => atServer(j), 30000);
ok(times(front, j) === 1 && times(back, j) === 0, 'the tab the person sees leads and sends');
await hide(back, false);
await sleep(2000);
const k = await mark(back);
await until('the mark at the server', () => atServer(k), 30000);
ok(times(front, k) === 1 && times(back, k) === 0, 'and keeps the lead while both are seen');

// the device has no room, and the person goes on in another tab: what only the one put away holds reaches the server all the same
await setOnline(false, front, back);
await front.page.evaluate(() => {
  window.full = true;
  const set = Storage.prototype.setItem;
  Storage.prototype.setItem = function (name, v) { if (window.full && /^fm7.(out|note)/.test(name)) throw new DOMException('full', 'QuotaExceededError'); return set.call(this, name, v); };
});
const tapped = await tap(front);
const before = await leader();
await hide(front, true);
await until('the other tab to lead', async () => (await leader()) !== before);
await setOnline(true);
await front.page.evaluate(() => { window.full = false; });
const n = await named(front, tapped);
await until('the mark at the server', () => atServer(n), 60000);
ok(times(back, n) === 1 && times(front, n) === 0, 'what a tab put away had no room for is handed over as soon as there is');
await hide(front, false);

// out with a Lauf in one tab; another is opened, which goes on in it, and is left without a word: the first is out all the same
await first.page.getByRole('button', { name: 'Fertig', exact: true }).first().click();
await distribute(first.page);
await first.page.waitForSelector('.workbar[role=region], .bench');
const laufOf = (house) => [first, second].flatMap((t) => t.sent).find((m) => m.key === house)?.lauf;
const h = await mark(first);
await until('the mark at the server', () => atServer(h), 30000);
const lauf = laufOf(h);
ok(lauf, 'a mark made out with a Lauf carries it');
const third = await tab(async (page) => { await page.waitForSelector('.bench, .workbar[role=region]'); });
await third.page.getByRole('button', { name: 'Konto und Einstellungen' }).click();
await third.page.getByText('Andere Aktion wählen').click();
await third.page.waitForSelector('.start');
const i = await mark(first);
await until('the next mark at the server', () => atServer(i), 30000);
ok(laufOf(i) === lauf, 'and so does the next one, after a tab that only looked on was left');
await third.page.close();
const goesOn = await first.page.evaluate(() => localStorage.getItem(Object.keys(localStorage).find((name) => name.startsWith('fm7/lauf/'))));
ok(JSON.parse(goesOn) === lauf, 'and a new start would go on in it');

// a tab goes on in the Lauf and is put away; the Lauf ends and the person is out with the next one in the first: the tab put away changes nothing
const out = async (page) => { await page.waitForSelector('.bench, .workbar[role=region]'); };
const idle = await tab(out);
await hide(idle, true);
const ended = await call('POST', `/v6/aktionen/${aktion}/push`, { body: { commands: [{ cid: 'tabs-end', body: { t: 'run-end', id: lauf } }] } });
ok(ended.json.answers[0].verdict.t === 'accepted', 'the Lauf is ended');
await first.page.getByRole('button', { name: 'Fertig', exact: true }).first().click();
await distribute(first.page);
await first.page.waitForSelector('.workbar[role=region], .bench');
const l = await mark(first);
await until('the mark at the server', () => atServer(l), 30000);
const next = laufOf(l);
ok(next && next !== lauf, 'a mark carries the next Lauf');
// (the person closes the tabs they used: the one put away is left alone, leads, and stores the outbox)
const led2 = await leader();
await second.page.close();
await first.page.close();
const leads = () => idle.page.evaluate(() => localStorage.getItem(Object.keys(localStorage).find((k) => k.startsWith('fm7/who/'))));
await until('the tab put away to lead', async () => (await leads()) !== led2);
await sleep(1000);
first = await tab(out);
const m = await mark(first);
await until('the mark at the server', () => atServer(m), 30000);
ok(laufOf(m) === next, 'and a new start goes on in that one');
second = await tab(out);
await idle.page.close();


// signed out in one tab: nothing of the person stays on the device, whatever the other tab still does
await second.page.getByRole('button', { name: 'Fertig', exact: true }).first().click();
await second.page.getByRole('button', { name: 'Konto und Einstellungen' }).click();
await second.page.getByText('Andere Aktion wählen').click();
await second.page.getByRole('button', { name: 'Abmelden', exact: true }).click();
await first.page.waitForSelector('.start', { timeout: 10000 });
await sleep(2500);
const left = await second.page.evaluate(() => Object.keys(localStorage).filter((k) => /^fm7\/(out|base|stale|note|who|no|lauf|away)\//.test(k)));
ok(left.length === 0, `signed out in one tab, the other is out too and leaves nothing behind (${left})`);

ok(errors.length === 0, `no errors in the pages: ${errors.slice(0, 3).join(' | ')}`);
await browser.close();
console.log(`tabs flow: ${checks} checks passed`);
