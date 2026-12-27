// Without the network, against the real server on workerd (run by scripts/fm-edge-local.sh): what was done in a Gebiet worked with before is still
// there after a restart; where the device lacks the marks or the houses of a Gebiet it says so, and writes no status it only guessed.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { readField } from './field.mjs';

const { chromium } = createRequire(import.meta.url)('playwright');
const base = process.env.BASE;
const PIECE = JSON.parse(process.env.PIECE);
const DONE = 1;
let checks = 0;
const ok = (c, what) => { checks++; assert.ok(c, what); };
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
async function until(what, test, ms = 20000) {
  const end = Date.now() + ms;
  while (!(await test())) {
    if (Date.now() > end) assert.fail(`timed out waiting for ${what}`);
    await sleep(100);
  }
}

// an Aktion with six Gebiete side by side on one piece of map, over the API
let cookie;
async function call(method, path, { body, raw, key } = {}) {
  const headers = { origin: base, ...(cookie && { cookie }), ...(key && { 'x-setup-key': key }), ...(body && { 'content-type': 'application/json' }) };
  const res = await fetch(base + path, { method, headers, body: raw ?? (body && JSON.stringify(body)) });
  cookie ??= res.headers.get('set-cookie')?.split(';')[0];
  return { status: res.status, json: await res.json().catch(() => null) };
}
const org = (await call('POST', '/v6/organisations', { key: process.env.SETUP_KEY, body: { name: 'Verein Offline', owner: { handle: 'olga', display_name: 'Olga', password: 'correct horse battery' } } })).json.organisation.id;
const aktion = (await call('POST', '/v6/aktionen', { body: { org_id: org, name: 'Winter' } })).json.aktion.id;
assert.ok([200, 201].includes((await call('PUT', `/v7/pieces/${PIECE.name}`, { raw: readFileSync(process.env.PIECE_FILE) })).status));
const [xs, ys] = [0, 1].map((i) => PIECE.ring.map((p) => p[i]));
const [west, south, east, north] = [Math.min(...xs), Math.min(...ys), Math.max(...xs), Math.max(...ys)];
const NAMES = ['Weide', 'Mitte', 'Osten', 'Westen', 'Mole', 'Ofen'];
const strip = (i) => {
  const [a, b] = [i % 3, (i % 3) + 1].map((n) => west + ((east - west) * n) / 3);
  const [c, d] = [Math.floor(i / 3), Math.floor(i / 3) + 1].map((n) => south + ((north - south) * n) / 2);
  return [[a, c], [b, c], [b, d], [a, d]];
};
const bodies = [
  { t: 'gruppe', gruppe: { id: 'nord', name: 'Nord', color: 0, base_rev: 0 } },
  ...NAMES.flatMap((name, i) => [
    { t: 'gebiet', gebiet: { id: name.toLowerCase(), art: 'austeilen', gruppe: 'nord', name, ring: strip(i), base_rev: 0 } },
    { t: 'map-pin', gebiet: name.toLowerCase(), base_rev: 1, map: { pins: [{ cell: PIECE.cell, name: PIECE.name }], engine: 'e2e', houses: 0 } },
  ]),
];
const pushed = await call('POST', `/v6/aktionen/${aktion}/push`, { body: { commands: bodies.map((body, i) => ({ cid: `offline-${i}`, body })) } });
ok(pushed.json.answers.every((a) => a.verdict.t === 'accepted'), 'the Aktion is furnished');

const browser = await chromium.launch();
const errors = [];
async function device() {
  const context = await browser.newContext({ viewport: { width: 1440, height: 900 } });
  await context.addInitScript(readField);
  await context.route('https://tiles.openfreemap.org/**', (r) => r.abort());
  return context;
}
/** The app started anew on this device, in the Aktion. */
async function start(context) {
  for (const page of context.pages()) await page.close();
  const page = await context.newPage();
  page.on('pageerror', (e) => errors.push(String(e)));
  page.on('console', (m) => { if (/panicked/.test(m.text())) errors.push(m.text()); });
  // (passkeys and the cookie need a name, not an address)
  await page.goto(base.replace('127.0.0.1', 'localhost') + '/?debug');
  await page.waitForSelector('#splash', { state: 'detached' });
  const signIn = page.getByLabel('Passwort');
  const aktionen = page.locator('.start .list-item:has-text("Winter")');
  const goOn = page.getByRole('button', { name: 'Weiter in Winter' });
  await signIn.or(aktionen).or(goOn).first().waitFor();
  if (await signIn.count()) {
    await page.getByLabel('Name').fill('olga');
    await signIn.fill('correct horse battery');
    await page.locator('.start-card .btn.filled').first().click();
  }
  await aktionen.or(goOn).first().click();
  await page.waitForSelector('.shell.desktop');
  return page;
}
async function workIn(page, name) {
  const done = page.getByRole('button', { name: 'Fertig', exact: true });
  if (await done.count()) await done.first().click();
  await page.locator(`.panel .list-item:has-text("${name}")`).click();
  await page.getByText('Hier verteilen').click();
}
const houses = (page) => page.waitForFunction(() => window.__field.all('houses').length > 0, null, { timeout: 20000 });
const state = (page, key) => page.evaluate((k) => window.__field.state('houses', k).s, key);
const shows = (page, key, s) => page.waitForFunction(([k, s]) => window.__field.state('houses', k).s === s, [key, s], { timeout: 15000 });
/** Tap this house, or the first there is. Answers its number, which is the same on every device. */
async function tap(page, key) {
  await houses(page);
  const at = await page.evaluate((key) => {
    const f = window.__field.all('houses').find((x) => key === undefined || x.key === key);
    const r = f.geometry.coordinates[0];
    window.__fmMap.jumpTo({ center: [(r[0][0] + r[2][0]) / 2, (r[0][1] + r[2][1]) / 2], zoom: 18 });
    return f.key;
  }, key);
  await sleep(500);
  const box = await page.locator('.maplibregl-canvas').boundingBox();
  await page.mouse.click(box.x + box.width / 2, box.y + box.height / 2);
  return at;
}
const marks = async (gebiet) => JSON.stringify((await call('GET', `/v6/aktionen/${aktion}/marks?gebiet=${gebiet}`)).json);
const waiting = (page) => page.evaluate(() => Object.keys(localStorage).filter((k) => k.startsWith('fm7/out/')).map((k) => localStorage.getItem(k)).join().includes('"h:'));
const hint = (page) => page.locator('.map-job.missing');

// somebody else has done a house in the Osten
const other = await device();
const there = await start(other);
await workIn(there, 'Osten');
const theirs = await tap(there);
await shows(there, theirs, DONE);
await until('their mark at the server', async () => (await marks('osten')).includes('h:'));
await other.close();

// 1. worked in the Westen, then in the Mitte: both are there after a restart without the network, with what was done
const mine = await device();
let page = await start(mine);
// (the first page fetches past the worker that keeps the pieces, so it starts once more)
await page.evaluate(() => navigator.serviceWorker.ready.then(() => true));
page = await start(mine);
await workIn(page, 'Westen');
const west1 = await tap(page);
await shows(page, west1, DONE);
await until('my mark at the server', async () => (await marks('westen')).includes('h:'));
await workIn(page, 'Mitte');
const mid = await tap(page);
await shows(page, mid, DONE);
await until('the other mark at the server', async () => (await marks('mitte')).includes('h:'));
// (the copy is written a moment after what it holds came)
await sleep(3000);
await mine.setOffline(true);
page = await start(mine);
for (const [name, key] of [['Westen', west1], ['Mitte', mid]]) {
  await workIn(page, name);
  await houses(page);
  await shows(page, key, DONE);
}
await sleep(2500);
ok((await hint(page).count()) === 0, 'done stays done in a Gebiet worked with before, and nothing is said to be missing');

// 2. never opened here: its houses are there (their piece is), what is done in it is not
await workIn(page, 'Osten');
await houses(page);
await hint(page).waitFor({ timeout: 10000 });
ok(/Stand nicht bekannt/.test(await hint(page).innerText()), 'it says that nobody here knows what is done');
ok((await state(page, theirs)) !== DONE, 'and it does not know it either');
// Gebiete that bring nothing do not push out what is here
for (const name of ['Weide', 'Mole']) {
  await workIn(page, name);
  await hint(page).waitFor({ timeout: 10000 });
}
page = await start(mine);
await workIn(page, 'Westen');
await houses(page);
await shows(page, west1, DONE);
ok(true, 'and looking into others without the network costs nothing of what is known');
await workIn(page, 'Osten');
// (the Westen has no hint: now it is the Osten that is open)
await hint(page).waitFor({ timeout: 10000 });
await tap(page, theirs);
await shows(page, theirs, DONE);
await tap(page, theirs);
await sleep(500);
ok((await state(page, theirs)) === DONE, 'a second tap does not turn it to open, which might wipe out what others did');
ok(await page.getByRole('button', { name: 'Zurück', exact: true }).first().isDisabled(), 'and there is nothing to put back that it would have to guess');
await mine.setOffline(false);
await hint(page).waitFor({ state: 'detached', timeout: 60000 });
await until('the outbox to empty', async () => !(await waiting(page)), 60000);
await shows(page, theirs, DONE);
const third = await device();
const fresh = await start(third);
await workIn(fresh, 'Osten');
await houses(fresh);
await shows(fresh, theirs, DONE);
ok(true, 'the house stays done for everybody');
await third.close();

// 3. its piece of map is not here
await page.evaluate(() => caches.delete('fm-pieces'));
await mine.setOffline(true);
page = await start(mine);
await workIn(page, 'Westen');
await hint(page).waitFor({ timeout: 10000 });
ok(/Häuser in Westen fehlen/.test(await hint(page).innerText()), 'an empty map says what is missing');
if (process.env.SHOTS) await page.screenshot({ path: `${process.env.SHOTS}/offline-fehlt.png` });
// on a phone the list is a page of its own: the button ends the marking and leads there, and the hint leaves the buttons of the map free
await page.setViewportSize({ width: 360, height: 740 });
await page.waitForSelector('.shell.phone');
await sleep(500);
if (process.env.SHOTS) await page.screenshot({ path: `${process.env.SHOTS}/offline-fehlt-360.png` });
const covered = await page.evaluate(() => {
  const h = document.querySelector('.map-job.missing').getBoundingClientRect();
  return [...document.querySelectorAll('.rail button')].filter((b) => b.checkVisibility()).filter((b) => { const r = b.getBoundingClientRect(); return r.left < h.right && r.right > h.left && r.top < h.bottom && r.bottom > h.top; }).map((b) => b.getAttribute('aria-label'));
});
assert.deepEqual(covered, [], 'the hint lies on no button of the map');
await hint(page).getByRole('button', { name: 'Gebiete' }).click();
await page.locator('.page-title', { hasText: 'Gebiete' }).waitFor({ timeout: 5000 });
await page.locator('.list-item:has-text("Mitte")').waitFor({ timeout: 5000 });
ok((await page.locator('.bench').count()) === 0, 'the hint leads to the other Gebiete, also on a phone');
await page.setViewportSize({ width: 1440, height: 900 });
await page.waitForSelector('.shell.desktop');
await workIn(page, 'Westen');
await hint(page).waitFor({ timeout: 10000 });
await mine.setOffline(false);
await hint(page).waitFor({ state: 'detached', timeout: 60000 });
await houses(page);
await shows(page, west1, DONE);
ok(true, 'and they come by themselves with the network');

assert.deepEqual(errors, [], 'no errors in the pages');
await browser.close();
console.log(`offline flow: ${checks} checks passed`);
