// A day out against the real server on workerd (run by scripts/fm-edge-local.sh): what one person does while somebody else changes the same thing,
// and what is left of one Gebiet in the next. The person works in the browser, the others over the API.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { readField } from './field.mjs';

const { chromium } = createRequire(import.meta.url)('playwright');
const base = process.env.BASE;
const seen = base.replace('127.0.0.1', 'localhost');
const PIECE = JSON.parse(process.env.PIECE);
// (a name of its own each time: the server may have seen this flow before)
const handle = `alma${Date.now().toString(36)}`;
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

let cookie;
async function call(method, path, { body, raw, key } = {}) {
  const headers = { origin: base, ...(cookie && { cookie }), ...(key && { 'x-setup-key': key }), ...(body && { 'content-type': 'application/json' }) };
  const res = await fetch(base + path, { method, headers, body: raw ?? (body && JSON.stringify(body)) });
  cookie ??= res.headers.get('set-cookie')?.split(';')[0];
  return { status: res.status, json: await res.json().catch(() => null) };
}
const org = (await call('POST', '/v6/organisations', { key: process.env.SETUP_KEY, body: { name: 'Verein Alltag', owner: { handle, display_name: 'Alma', password: 'correct horse battery' } } })).json.organisation.id;
const aktion = (await call('POST', '/v6/aktionen', { body: { org_id: org, name: 'Winter' } })).json.aktion.id;
assert.ok([200, 201].includes((await call('PUT', `/v7/pieces/${PIECE.name}`, { raw: readFileSync(process.env.PIECE_FILE) })).status));
let cid = 0;
async function push(...bodies) {
  const { json } = await call('POST', `/v6/aktionen/${aktion}/push`, { body: { commands: bodies.map((body) => ({ cid: `alltag-${cid++}`, body })) } });
  for (const a of json.answers) assert.equal(a.verdict.t, 'accepted', JSON.stringify(a.verdict));
}
const world = async () => (await call('GET', `/v6/aktionen/${aktion}/snapshot`)).json;
/** A Gebiet as the server has it. */
const atServer = async (id) => { const find = (x) => x && typeof x === 'object' && (x.id === id && x.ring ? x : Object.values(x).map(find).find(Boolean)); return find(await world()); };
/** Somebody else changes a Gebiet. */
async function change(id, what) {
  const { rev, name, gruppe, ring } = await atServer(id);
  await push({ t: 'gebiet', gebiet: { id, art: 'austeilen', gruppe, name, ring, base_rev: rev, ...what } });
}
// (the piece holds two Gebiete side by side; those whose map the app makes itself lie north of them)
const [w, y] = PIECE.ring[0];
const [e, n] = PIECE.ring[2];
const north = (from, to) => { const [x0, x1, y0, y1] = [w + from * (e - w), w + to * (e - w), n + 0.2 * (n - y), n + 1.2 * (n - y)]; return [[x0, y0], [x1, y0], [x1, y1], [x0, y1]]; };
const pin = (gebiet) => ({ t: 'map-pin', gebiet, base_rev: 1, map: { pins: [{ cell: PIECE.cell, name: PIECE.name }], engine: 'e2e', houses: 40 } });
const gebiet = (id, name, gruppe, ring) => ({ t: 'gebiet', gebiet: { id, art: 'austeilen', gruppe, name, ring, base_rev: 0 } });
await push(
  { t: 'gruppe', gruppe: { id: 'nord', name: 'Nord', color: 0, base_rev: 0 } },
  { t: 'gruppe', gruppe: { id: 'sued', name: 'Süd', color: 4, base_rev: 0 } },
  gebiet('nordstadt', 'Nordstadt', 'nord', PIECE.ring),
  gebiet('oststadt', 'Oststadt', 'nord', PIECE.beside),
  pin('nordstadt'),
  pin('oststadt'),
);

const browser = await chromium.launch();
const errors = [];
let slow = 0;
let online = true;
const sockets = new Set();
/** A browser of its own at the first screen. */
async function device() {
  const context = await browser.newContext({ viewport: { width: 1440, height: 900 } });
  await context.addInitScript(readField);
  await context.route('https://tiles.openfreemap.org/**', (r) => r.abort());
  await context.route(/\/v7\/karte\//, (r) => r.fulfill({ status: 404, body: '' }));
  // (the made-up map source, as slow as a busy one)
  await context.route(/\/api\/interpreter/, async (route) => {
    const box = /\((-?[\d.]+),(-?[\d.]+),(-?[\d.]+),(-?[\d.]+)\)/.exec(decodeURIComponent((route.request().postData() ?? '').replace(/\+/g, ' ')));
    await sleep(slow);
    const body = execFileSync(process.env.OVERPASS_BIN, box.slice(1, 5), { maxBuffer: 256 * 1024 * 1024 });
    await route.fulfill({ status: 200, body, headers: { 'access-control-allow-origin': '*', 'content-type': 'application/json' } });
  });
  await context.routeWebSocket(/\/live$/, (ws) => {
    if (!online) return void ws.close();
    ws.connectToServer();
    sockets.add(ws);
  });
  const page = await context.newPage();
  page.on('pageerror', (e) => errors.push(String(e)));
  page.on('console', (m) => { if (/panicked/.test(m.text())) errors.push(m.text()); });
  // (everything the app says, also what is gone again by the time one looks)
  await page.addInitScript(() => {
    window.said = [];
    const look = () => { for (const el of document.querySelectorAll('.snackbar.open')) { const text = el.textContent.trim(); if (window.said.at(-1) !== text) window.said.push(text); } };
    new MutationObserver(look).observe(document, { subtree: true, childList: true, characterData: true, attributes: true });
  });
  await page.goto(`${seen}/?debug`);
  await page.waitForSelector('#splash', { state: 'detached' });
  return page;
}
const said = (page) => page.evaluate(() => window.said.join(' | '));
const row = (page, name) => page.locator('.panel .list-item', { hasText: name });
const button = (page, name) => page.getByRole('button', { name, exact: true }).first();
async function work(page, name) {
  await row(page, name).click();
  await page.getByText('Hier verteilen').click();
  await page.waitForFunction(() => window.__field.all('houses').length > 20, null, { timeout: 20000 });
}
/** Tap a house nobody marked yet. */
async function mark(page) {
  const found = await page.waitForFunction(() => window.__field.all('houses').find((x) => !x.s), null, { timeout: 20000 });
  const key = await found.evaluate((f) => {
    const r = f.geometry.coordinates[0];
    window.__fmMap.jumpTo({ center: [(r[0][0] + r[2][0]) / 2, (r[0][1] + r[2][1]) / 2], zoom: 18 });
    return f.key;
  });
  await sleep(500);
  const box = await page.locator('.maplibregl-canvas').boundingBox();
  await page.mouse.click(box.x + box.width / 2, box.y + box.height / 2);
  await page.waitForFunction((k) => window.__field.state('houses', k).s === 1, key, { timeout: 10000 });
}
const percent = async (page, name) => Number(/(\d+)\s*%/.exec(await row(page, name).innerText())?.[1]);
const marks = async (id) => (JSON.stringify((await call('GET', `/v6/aktionen/${aktion}/marks?gebiet=${id}`)).json).match(/"h:[^"]+"/g) ?? []).length;

const alma = await device();
await alma.getByLabel('Name').fill(handle);
await alma.getByLabel('Passwort').fill('correct horse battery');
await alma.locator('.start-card .btn.filled').first().click();
await alma.locator('.start .list-item:has-text("Winter")').click();
await alma.waitForSelector('.shell');

// done in a Gebiet: how far it is stays as it was seen, before the server has heard of it and after
await work(alma, 'Nordstadt');
for (let i = 0; i < 4; i++) await mark(alma);
await button(alma, 'Fertig').click();
const shown = [];
for (let i = 0; i < 40; i++) {
  shown.push(await percent(alma, 'Nordstadt'));
  await sleep(200);
}
ok(shown[0] > 0 && shown.every((p) => p === shown[0]), `the progress stays after „Fertig“ (${[...new Set(shown)].join(', ')} %)`);
await until('the marks at the server', async () => (await marks('nordstadt')) === 4);

// a step back belongs to the Gebiet it was made in
await work(alma, 'Oststadt');
ok(await button(alma, 'Zurück').isDisabled(), 'in a Gebiet just entered there is nothing to take back');
await mark(alma);
ok(await button(alma, 'Zurück').isEnabled(), 'what is marked in it can be');
await button(alma, 'Zurück').click();
ok((await marks('nordstadt')) === 4, 'and the Gebiet before keeps its marks');
await button(alma, 'Fertig').click();
await work(alma, 'Nordstadt');
await button(alma, 'Zurück').click();
await button(alma, 'Fertig').click();
const steppedBack = await percent(alma, 'Nordstadt');
ok(steppedBack < shown[0], `back in it, its own last step can be taken back (${steppedBack} %)`);
await work(alma, 'Oststadt');

// somebody deletes the Gebiet the person is marking in
const { rev } = await atServer('oststadt');
await push({ t: 'gebiet-remove', id: 'oststadt', base_rev: rev });
await alma.waitForSelector('.bench', { state: 'detached' });
await until('the reason', async () => (await said(alma)).includes('wurde gelöscht'));
ok((await alma.locator('.bench').count()) === 0, 'the bench goes with a deleted Gebiet, and the person is told');

// a Gebiet just drawn is refused: somebody drew there meanwhile. That is the reason said, not that it was deleted
online = false;
for (const ws of sockets) await ws.close();
sockets.clear();
await alma.evaluate((center) => window.__fmMap.jumpTo({ center, zoom: 17 }), [(w + e) / 2, y - (n - y)]);
await sleep(500);
await alma.getByRole('searchbox', { name: 'Suchen oder Befehl' }).fill('Neues Gebiet');
await alma.locator('.search-results .list-item', { hasText: 'Neues Gebiet' }).first().click();
await alma.waitForSelector('.bench');
const canvas = await alma.locator('.maplibregl-canvas').boundingBox();
for (const [dx, dy] of [[-120, -120], [120, -120], [120, 120], [-120, 120]]) {
  await alma.mouse.click(canvas.x + canvas.width / 2 + dx, canvas.y + canvas.height / 2 + dy);
  await sleep(350);
}
await button(alma, 'Fertig').click();
await alma.getByLabel('Name des Gebiets').fill('Zu spät');
await button(alma, 'Speichern').click();
await row(alma, 'Zu spät').waitFor();
await push(gebiet('frueher', 'Früher', 'nord', north(0, 1).map(([lon, lat]) => [lon, lat - 2.2 * (n - y)])));
const saidBefore = (await said(alma)).length;
online = true;
await row(alma, 'Zu spät').waitFor({ state: 'detached', timeout: 60000 });
await alma.waitForSelector('.bench', { state: 'detached' });
// (the device sees by itself that it cannot stand, the server says so with the next beat)
await until('the refusal', async () => (await said(alma)).slice(saidBefore).includes('Nicht gespeichert'));
const reason = (await said(alma)).slice(saidBefore);
ok(!reason.includes('gelöscht'), `a refused Gebiet is not called deleted (${reason})`);

// or gives it to another Gruppe, whose Gebiete the person does not see into
const invited = await call('POST', '/v6/invites', { body: { role: 'member', label: 'Team', scope: { kind: 'gruppe', org, aktion, gruppe: 'nord' } } });
assert.ok(invited.json?.code, JSON.stringify(invited));
const ben = await device();
await ben.getByLabel('Einladungscode').fill(invited.json.code);
await ben.getByLabel('Dein Name').fill('Ben');
await ben.locator('.start-card .btn.filled:has-text("Beitreten")').click();
await ben.waitForSelector('.shell');
await work(ben, 'Nordstadt');
await change('nordstadt', { gruppe: 'sued' });
await ben.waitForSelector('.bench', { state: 'detached' });
await until('the reason', async () => (await said(ben)).includes('Nordstadt gehört nicht mehr zu deinen Gebieten'));
ok((await ben.locator('.bench').count()) === 0, 'nor does the bench stay in a Gebiet that is given away');

// a Gebiet gets another name while its map is made: the map comes all the same
slow = 3000;
const making = async (name) => {
  await alma.locator('.map-status').getByRole('button', { name: 'Kartendaten laden' }).click();
  await alma.locator('.map-job', { hasText: name }).locator('.map-job-step').waitFor();
};
await push(gebiet('weststadt', 'Weststadt', 'nord', north(0, 0.4)));
await making('Weststadt');
await change('weststadt', { name: 'Westviertel' });
await row(alma, 'Westviertel').waitFor();
await until('the map', async () => (await atServer('weststadt')).map, 40000);
ok((await atServer('weststadt')).name === 'Westviertel' && !(await said(alma)).includes('jemand anderes'), 'a new name does not stop the map');

// it gets another outline meanwhile: the map of the old one is for nobody, and that is no failure
await push(gebiet('hafen', 'Hafen', 'nord', north(0.5, 0.9)));
await making('Hafen');
await change('hafen', { ring: north(0.5, 1) });
await until('the old map to be given up', async () => (await alma.locator('.map-job .progress').count()) === 0, 40000);
ok((await alma.locator('.map-job.failed').count()) === 0 && !(await said(alma)).includes('jemand anderes'), 'an outdated map goes without a word');
await making('Hafen');
await until('the map of the new outline', async () => (await atServer('hafen')).map, 40000);
ok(true, 'and the new outline gets its own');

ok(errors.length === 0, `no errors in the pages: ${errors.slice(0, 3).join(' | ')}`);
await browser.close();
console.log(`alltag flow: ${checks} checks passed`);
