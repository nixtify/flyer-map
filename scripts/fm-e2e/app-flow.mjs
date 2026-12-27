// The app in a browser against the real server on workerd (run by scripts/fm-edge-local.sh after the edge flow): sign in, choose the
// Aktion, the houses come from KV, a mark reaches a second device that joined with a code, and a device that is offline for a while
// keeps its edits and delivers them when it is back.
import { audit } from './audit.mjs';
import { readField } from './field.mjs';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
import { createRequire } from 'node:module';

const { chromium } = createRequire(import.meta.url)('playwright');
const base = process.env.BASE;
// the browser uses the name localhost: passkeys need a domain, not an address
const pageBase = base.replace('127.0.0.1', 'localhost');
const SETUP_KEY = process.env.SETUP_KEY;
const PIECE = JSON.parse(process.env.PIECE);
const pieceBytes = readFileSync(process.env.PIECE_FILE);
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

async function call(method, path, { body, raw, cookie } = {}) {
  const headers = { origin: base };
  if (cookie) headers.cookie = cookie;
  if (body !== undefined) headers['content-type'] = 'application/json';
  const res = await fetch(base + path, { method, headers, body: raw ?? (body === undefined ? undefined : JSON.stringify(body)) });
  const text = await res.text();
  let json = null; try { json = JSON.parse(text); } catch { /* none */ }
  return { status: res.status, json, cookie: res.headers.get('set-cookie')?.split(';')[0] };
}
let cid = 0;
const command = (body) => ({ cid: `app-${Date.now().toString(36)}-${cid++}`, body });

// the Aktion, made over the API: an owner with a password, a Gruppe, a Gebiet with its map pinned, an invitation for a member
const res = await fetch(base + '/v6/organisations', { method: 'POST', headers: { origin: base, 'content-type': 'application/json', 'x-setup-key': SETUP_KEY }, body: JSON.stringify({ name: 'Verein App', owner: { handle: 'lea', display_name: 'Lea', password: 'correct horse battery' } }) });
const owner = res.headers.get('set-cookie').split(';')[0];
const org = (await res.json()).organisation.id;
const aktion = (await call('POST', '/v6/aktionen', { body: { org_id: org, name: 'Frühjahr' }, cookie: owner })).json.aktion.id;
// 200: a flow before this one brought the same bytes already
assert.ok([200, 201].includes((await call('PUT', `/v7/pieces/${PIECE.name}`, { raw: pieceBytes, cookie: owner })).status));
const pushed = await call('POST', `/v6/aktionen/${aktion}/push`, { cookie: owner, body: { commands: [
  command({ t: 'gruppe', gruppe: { id: 'nord', name: 'Nord', color: 0, base_rev: 0 } }),
  command({ t: 'gebiet', gebiet: { id: 'nordstadt', art: 'austeilen', gruppe: 'nord', name: 'Nordstadt', ring: PIECE.ring, base_rev: 0 } }),
  command({ t: 'map-pin', gebiet: 'nordstadt', base_rev: 1, map: { pins: [{ cell: PIECE.cell, name: PIECE.name }], engine: 'e2e', houses: 0 } }),
] } });
ok(pushed.json.answers.every((a) => a.verdict.t === 'accepted'), 'the Aktion is furnished');
const invite = await call('POST', '/v6/invites', { body: { role: 'member', scope: { kind: 'gruppe', org, aktion, gruppe: 'nord' } }, cookie: owner });

const browser = await chromium.launch();
const errors = [];
const STREET_STYLE = { version: 8, sources: { probe: { type: 'geojson', data: { type: 'FeatureCollection', features: [] } } }, layers: [{ id: 'probe-ground', type: 'background', paint: { 'background-color': '#eeeeee' } }, { id: 'probe-roads', type: 'line', source: 'probe' }] };
async function device(width, height, kept = {}) {
  const context = await browser.newContext({ viewport: { width, height } });
  // the street map under ours is another site: here a small one stands in for it. The first request is never answered, the second refused,
  // then it is there
  const street = { asked: 0 };
  await context.route('https://tiles.openfreemap.org/**', (r) => {
    street.asked += 1;
    if (street.asked === 2) return r.abort();
    return street.asked > 2 ? r.fulfill({ json: STREET_STYLE }) : undefined;
  });
  // the settings this device kept from before
  await context.addInitScript(readField);
  await context.addInitScript((k) => { for (const [name, value] of Object.entries(k)) if (localStorage.getItem(name) === null) localStorage.setItem(name, value); }, kept);
  const page = await context.newPage();
  page.on('pageerror', (e) => errors.push(String(e)));
  // every refused request is looked at: only "who is signed in?" before signing in may answer 401
  page.on('console', (m) => { if (/panicked|Content Security Policy/.test(m.text())) errors.push(m.text()); });
  page.on('response', (r) => { if (r.status() >= 400 && !(r.status() === 401 && r.url().endsWith('/v6/me')) && !r.url().includes('passkey-options') && !r.url().includes('/api/interpreter')) errors.push(`${r.status()} ${new URL(r.url()).pathname}`); });
  await page.goto(pageBase + '/?debug');
  await page.waitForSelector('#splash', { state: 'detached' });
  return { context, page, street };
}
/** To a place of a phone by its tile, out of the menu at the bottom left. */
const tile = async (page, name) => { await page.getByRole('button', { name: 'Menü', exact: true }).click(); await page.locator('.menu-tiles.open .tile', { hasText: name }).click(); };
// where the map comes from, as a person sees it: every name nothing lies on, not even at its edge, with the page it leads to
const credits = (page) => page.evaluate(() => [...document.querySelectorAll('.credit a')].filter((a) => {
  const r = a.getBoundingClientRect();
  return [r.left + 2, r.right - 2].every((x) => [r.top + 1, r.top + r.height / 2, r.bottom - 1].every((y) => a.contains(document.elementFromPoint(x, y))));
}).map((a) => `${a.textContent} ${a.href}`));
const OSM = '© OpenStreetMap https://www.openstreetmap.org/copyright';
const houseState = (page, key) => page.evaluate((k) => window.__field.state('houses', k).s ?? 0, key);

// 1. Lea on a desktop: sign in, choose the Aktion, work in the Nordstadt
const lea = await device(1440, 900);
await lea.page.getByLabel('Name').fill('lea');
await lea.page.getByLabel('Passwort').fill('correct horse battery');
await lea.page.locator('.start-card .btn.filled').first().click();
// a new Aktion, from the start page (FEATURES.md P3): for who may make one. Its name tries to be more than a name
const STRANGE = 'Sommer <img src=x onerror="window.strange=1">';
await lea.page.locator('.start').getByRole('button', { name: 'Neue Aktion' }).click();
await lea.page.locator('.dialog.open input').fill(STRANGE);
await lea.page.locator('.dialog.open').getByRole('button', { name: 'Anlegen' }).click();
const made = await lea.page.waitForFunction(() => [...document.querySelectorAll('.start .list-item')].some((r) => r.textContent.includes('Sommer')), null, { timeout: 10000 }).then(() => true, () => false);
ok(made, 'a new Aktion is made from the start page');
const strange = lea.page.locator('.start .list-item:has-text("Sommer")');
ok((await strange.textContent()).includes(STRANGE) && (await strange.locator('img').count()) === 0 && !(await lea.page.evaluate(() => window.strange)), 'and a name stays a name, whatever is written in it');
await lea.page.locator('.start .list-item:has-text("Frühjahr")').click();
await lea.page.waitForSelector('.shell.desktop');
ok(true, 'signed in and in the Aktion');
await lea.page.locator('.panel .list-item:has-text("Nordstadt")').click();
await lea.page.getByText('Hier verteilen').click();
await lea.page.waitForFunction(() => window.__field.all('houses').length > 20, null, { timeout: 15000 }).catch(async (e) => {
  console.log('  state:', JSON.stringify(await lea.page.evaluate(() => ({ houses: window.__field.all('houses').length, dots: window.__field.all('dots').length, zoom: window.__fmMap?.getZoom(), sheet: document.querySelector(':is(.sheet.open, .shell ~ .page) h2')?.textContent, bar: !!document.querySelector('.workbar[role=region]') }))));
  throw e;
});
ok(lea.street.asked === 1, `the houses came from KV, and are drawn while the street map does not answer (asked ${lea.street.asked}×)`);
// it answers after all: laid under everything of ours, without a reload
await lea.page.waitForFunction(() => window.__fmMap.getLayer('probe-roads'), null, { timeout: 90000 });
const order = await lea.page.evaluate(() => window.__fmMap.getStyle().layers.map((l) => l.id));
ok(order.indexOf('ground') < order.indexOf('probe-ground') && order.indexOf('probe-roads') < order.findIndex((id) => id === 'base-casing'), `the street map lies between our ground and our layers (${order.join(' ')})`);
const counted = JSON.parse(await lea.page.evaluate(() => window.__fmDiag())).counters;
ok(lea.street.asked === 3 && counted['map.basemap.failed'] === 2 && !counted['net.failed'], `asked again after silence and after a refusal, and not counted against our server (asked ${lea.street.asked}×, ${counted['map.basemap.failed']}, ${counted['net.failed']})`);
const sources = await credits(lea.page);
ok(sources.length === 3 && sources.some((n) => n.startsWith('© OpenMapTiles ')) && sources.includes(OSM), `the map names its sources while a Lauf is under way (${sources.join(', ')})`);
await lea.page.setViewportSize({ width: 360, height: 780 });
await lea.page.waitForSelector('.shell.phone .bench');
await sleep(600);
const must = async () => { const c = await credits(lea.page); return c.includes(OSM) && c.some((n) => n.startsWith('© OpenMapTiles ')); };
ok(await must(), 'and on a small phone what the licences ask for stands free under the bar for marking');
// the width of the line is the device's font: the narrowest phone with a font much wider than ours
await lea.page.setViewportSize({ width: 320, height: 640 });
// (one font named, so that every machine measures the same)
const dress = (font, by) => lea.page.evaluate(([f, v]) => Object.assign(document.querySelector('.credit').style, { fontFamily: f, letterSpacing: v }), [font, by]);
await dress('"Liberation Sans"', '0.125rem');
await sleep(300);
ok(await must(), 'also on the narrowest phone with a wide font');
await dress('', '');
await lea.page.setViewportSize({ width: 360, height: 780 });
await sleep(300);
if (process.env.SHOTS) await lea.page.screenshot({ path: `${process.env.SHOTS}/quellen-360.png` });
await lea.page.setViewportSize({ width: 1440, height: 900 });
await lea.page.waitForSelector('.shell.desktop');
await sleep(600);
ok((await credits(lea.page)).length === 3, 'back on a wide window they stand beside the list, not under it');
if (process.env.SHOTS) await lea.page.screenshot({ path: `${process.env.SHOTS}/quellen-1440.png` });
// another colour scheme is another style: ours and the street map are put on again; without a network nobody is asked until it is back
const laidAgain = (d) => document.documentElement.dataset.theme === d && !!window.__fmMap.getLayer('probe-roads') && window.__field.all('houses').length > 20;
await lea.context.setOffline(true);
await lea.page.emulateMedia({ colorScheme: 'dark' });
await lea.page.waitForFunction(() => document.documentElement.dataset.theme === 'dark' && !window.__fmMap.getLayer('probe-roads') && window.__field.all('houses').length > 20, null, { timeout: 15000 });
await sleep(500);
ok(lea.street.asked === 3, `another colour scheme without a network: the houses are there, nobody is asked (asked ${lea.street.asked}×)`);
await lea.context.setOffline(false);
await lea.page.waitForFunction(laidAgain, 'dark', { timeout: 15000 });
await lea.page.emulateMedia({ colorScheme: 'light' });
await lea.page.waitForFunction(laidAgain, 'light', { timeout: 15000 });
ok(true, 'houses and street map come back with the network and with another colour scheme');
await lea.page.evaluate(() => window.__fmMap.jumpTo({ zoom: 17.3, center: window.__fmMap.getCenter() }));
await sleep(800);
const target = await lea.page.evaluate(() => {
  const m = window.__fmMap; const c = m.getContainer().getBoundingClientRect();
  for (const f of window.__field.all('houses')) {
    const r = f.geometry.coordinates[0]; const p = m.project([(r[0][0] + r[2][0]) / 2, (r[0][1] + r[2][1]) / 2]);
    if (p.x > 520 && p.x < c.width - 120 && p.y > 160 && p.y < c.height - 220 && !f.s) return { key: f.key, x: c.x + p.x, y: c.y + p.y };
  }
  return null;
});
ok(target, 'an open house on screen');
await lea.page.mouse.click(target.x, target.y);
await lea.page.waitForFunction((k) => window.__field.state('houses', k).s === 1, target.key);
ok(true, 'marked at once on her device');
// her list of people stays open beside the map while somebody joins (FEATURES.md B9)
await lea.page.getByRole('button', { name: 'Team', exact: true }).click();
await lea.page.waitForSelector('.panel .list-item');
ok(!(await lea.page.locator('.panel .list-headline').allTextContents()).some((h) => h.startsWith('Mio')), 'Mio is not in the list yet');

// 2. Mio on a phone: joins with the code, sees what Lea marked
const mio = await device(390, 844, { 'fm-basemap': 'off' });
await mio.page.getByLabel('Einladungscode').fill(invite.json.code);
await mio.page.getByLabel('Dein Name').fill('Mio');
await mio.page.locator('.start-card .btn.filled:has-text("Beitreten")').click();
await mio.page.waitForSelector('.shell.phone');
// an address is looked for before the map of its Gebiet is there (FEATURES.md N1): said, and it turns up without typing again
let give; const held = new Promise((r) => { give = r; });
await mio.context.route(/\/v7\/pieces\//, async (r) => { await held; await r.continue(); });
ok(true, 'the code leads right into its Aktion');
const looked = mio.page.getByRole('searchbox', { name: 'Suchen oder Befehl' });
await looked.click(); await looked.fill('Lindenweg');
const none = mio.page.locator('.search-none');
// (the Gebiete come a moment after the shell: until then there is nothing to be missing)
await none.filter({ hasText: 'fehlen hier die Adressen' }).waitFor({ timeout: 15000 }).catch(() => {});
const missing = await none.textContent();
ok(missing.includes('fehlen hier die Adressen'), `the search says that addresses are still missing (${missing.trim()})`);
give();
const turned = await mio.page.waitForSelector('.hits li:has-text("Lindenweg")', { timeout: 15000 }).then(() => true, () => false);
ok(turned, 'the address turns up once its map is there');
await looked.fill('Xqzzw');
ok(await mio.page.locator('.search-none').textContent().then((t) => t.trim()) === 'Nichts gefunden.', 'with every map there, nothing found is all it says');
await mio.context.unroute(/\/v7\/pieces\//);
// a Gebiet his Gruppe collects in, and then no longer: its addresses leave the open search and its sign the map, without a reload
const lager = { id: 'lager', art: 'abholen', einsammeln: 'nord', name: 'Lager', ring: PIECE.beside, base_rev: 0 };
const edited = async (...bodies) => assert.ok((await call('POST', `/v6/aktionen/${aktion}/push`, { cookie: owner, body: { commands: bodies.map(command) } })).json.answers.every((a) => a.verdict.t === 'accepted'), 'the edit is taken');
const sight = () => mio.page.evaluate(() => ({ found: document.querySelectorAll('.hits li').length, signs: (window.__fmMap.getSource('fm-signs')?.serialize().data.features ?? []).map((f) => f.properties.key).sort().join() }));
const comes = async (right) => { let s; for (let i = 0; i < 75; i++) { s = await sight(); if (right(s)) break; await sleep(200); } return [right(s), JSON.stringify(s)]; };
await looked.fill('Lager 1');
await edited({ t: 'gebiet', gebiet: lager }, { t: 'map-pin', gebiet: 'lager', base_rev: 1, map: { pins: [{ cell: PIECE.cell, name: PIECE.name }], engine: 'e2e', houses: 0 } });
const [given, withIt] = await comes((s) => s.found > 1 && s.signs === 'lager,nordstadt');
ok(given, `a Gebiet given to his Gruppe is there with its addresses and its sign (${withIt})`);
await edited({ t: 'gebiet', gebiet: { ...lager, einsammeln: undefined, base_rev: 2 } });
const [taken, without] = await comes((s) => !s.found && s.signs === 'nordstadt');
ok(taken, `taken from it, both are gone and the other Gebiet stays (${without})`);
await edited({ t: 'gebiet-remove', id: 'lager', base_rev: 3 });
await looked.fill(''); await mio.page.keyboard.press('Escape');
// once Mio is in the Aktion, Lea's open list shows him without a reload (B9: someone who joined by invitation was missing)
const joined = await lea.page.waitForFunction(() => [...document.querySelectorAll('.panel .list-headline')].some((h) => h.textContent.startsWith('Mio')), null, { timeout: 30000 }).then(() => true, () => false);
ok(joined, `who joins by invitation shows in the open list of people (${(await lea.page.locator('.panel .list-headline').allTextContents()).join(', ')})`);
await tile(mio.page, 'Gebiete');
await mio.page.locator('.page .list-item:has-text("Nordstadt")').click();
await mio.page.getByText('Hier verteilen').click();
await mio.page.waitForFunction((k) => window.__field.state('houses', k).s === 1, target.key, { timeout: 15000 }).catch(async (e) => {
  console.log('  phone:', JSON.stringify(await mio.page.evaluate((k) => ({ houses: window.__field.all('houses').length, state: window.__field.state('houses', k), sw: !!navigator.serviceWorker.controller, snack: document.querySelector('.snackbar')?.textContent }), target.key)));
  console.log('  errors:', errors.slice(0, 5));
  throw e;
});
ok(true, 'the member sees the mark of the other device');
ok(mio.street.asked === 0, `with the street map switched off its server is not asked (asked ${mio.street.asked}×)`);
const own = await credits(mio.page);
ok(own.length === 1 && own[0] === OSM, `and OpenStreetMap is still named: our streets and houses come from it (${own.join(', ')})`);

// at rest the two corners stand at the bottom: the line under them is free there too, also with the menu open
await mio.page.getByRole('button', { name: 'Fertig' }).click();
await mio.page.getByRole('button', { name: 'Menü', exact: true }).click();
await mio.page.waitForTimeout(600);
ok((await credits(mio.page)).includes(OSM), 'and stands free under the open menu');
await mio.page.keyboard.press('Escape');
await tile(mio.page, 'Gebiete');
await mio.page.locator('.page .list-item:has-text("Nordstadt")').click();
await mio.page.getByText('Hier verteilen').click();
await mio.page.waitForFunction((k) => window.__field.state('houses', k).s === 1, target.key, { timeout: 15000 });

// 3. Mio offline: marks are kept on the phone and go out when it is back
await mio.context.setOffline(true);
// a house both devices have loaded (the desktop shows more of the map than the phone; a house only the desktop has is no test of the phone)
const onPhone = await mio.page.evaluate(() => window.__field.all('houses').map((x) => x.key));
const second = await lea.page.evaluate(([skip, phone]) => {
  const m = window.__fmMap;
  const f = window.__field.all('houses').find((x) => x.key !== skip && phone.includes(x.key) && !x.s);
  if (!f) return { none: true, phone: phone.length, desk: window.__field.all('houses').length, free: window.__field.all('houses').filter((x) => !x.s).length, both: window.__field.all('houses').filter((x) => phone.includes(x.key)).length };
  return f.key;
}, [target.key, onPhone]);
if (typeof second !== 'number') console.log('  no house on both:', JSON.stringify(second));
const where = await mio.page.evaluate((k) => {
  const m = window.__fmMap; const f = window.__field.all('houses').find((x) => x.key === k); const r = f.geometry.coordinates[0];
  m.jumpTo({ center: [(r[0][0] + r[2][0]) / 2, (r[0][1] + r[2][1]) / 2], zoom: 17.5 }); return true;
}, second);
ok(where, 'the phone looks at the second house');
await sleep(600);
const vp = mio.page.viewportSize();
await mio.page.mouse.click(vp.width / 2, vp.height / 2);
await mio.page.waitForFunction((k) => window.__field.state('houses', k).s === 1, second);
const kept = await mio.page.evaluate(() => Object.keys(localStorage).filter((k) => k.startsWith('fm7/out/')).map((k) => JSON.parse(localStorage.getItem(k))));
ok(kept.some((o) => Object.values(o.marks ?? {}).some((m) => Object.keys(m).length > 0) || (o.inflight ?? []).length > 0), 'the edit is kept on the phone while offline');
await sleep(6000);
ok((await houseState(lea.page, second)) !== 1, 'and has not reached the other device');
// the search bar says so, and what a tap on it says is true; seen on the narrowest phone and a desktop, light and dark
const outgoing = mio.page.locator('.outgoing');
await outgoing.waitFor({ timeout: 15000 });
ok((await outgoing.locator('.outgoing-count').textContent()) === '1', 'the search bar counts the one edit that waits');
const size = mio.page.viewportSize();
for (const width of [360, 1280]) {
  for (const colorScheme of ['light', 'dark']) {
    await mio.page.setViewportSize({ width, height: 800 });
    await mio.page.emulateMedia({ colorScheme });
    await sleep(700);
    const breaches = await mio.page.evaluate(audit, '.top');
    ok(breaches.length === 0, `the sign keeps to the manifest at ${width} px, ${colorScheme} (${breaches.join('; ')})`);
    if (process.env.SHOTS) await mio.page.screenshot({ path: `${process.env.SHOTS}/ausgang-${width}-${colorScheme}.png` });
  }
}
await mio.page.setViewportSize(size);
await mio.page.emulateMedia({ colorScheme: 'light' });
await outgoing.click();
await mio.page.locator('.snackbar.open', { hasText: '1 Änderung wartet auf diesem Gerät' }).waitFor();
if (process.env.SHOTS) await mio.page.screenshot({ path: `${process.env.SHOTS}/ausgang-tipp.png` });
await mio.page.locator('.snackbar.open').getByRole('button', { name: 'Schließen' }).click();
// (it is there for a moment only: watched from before the network is back)
const arrives = mio.page.locator('.outgoing.arrived').waitFor({ timeout: 90000 });
await mio.context.setOffline(false);
await lea.page.waitForFunction((k) => window.__field.state('houses', k).s === 1, second, { timeout: 90000 });
ok(true, 'back online, the edit arrives');
await arrives;
await outgoing.waitFor({ state: 'detached', timeout: 10000 });
ok(true, 'the search bar says that the server has it, and then nothing more');

// 4. what a start without network rests on: the service worker holds the page, the app's files and the pieces of map seen
await mio.page.reload();
await mio.page.waitForSelector('#splash', { state: 'detached' });
await mio.page.waitForFunction(() => !!navigator.serviceWorker.controller, null, { timeout: 15000 });
const fromDevice = await mio.page.reload();
ok(fromDevice.fromServiceWorker() && fromDevice.headers()['x-frame-options'] === 'DENY', 'the page from the device keeps the headers it came with');
await mio.page.waitForSelector('#splash', { state: 'detached' });
// the copy of the Aktion lives in IndexedDB, the outbox beside it in localStorage has the room to itself
const where2 = await mio.page.evaluate(async () => {
  const db = await new Promise((res, rej) => { const r = indexedDB.open('fm7'); r.onsuccess = () => res(r.result); r.onerror = () => rej(r.error); });
  const keys = await new Promise((res) => { const r = db.transaction('kept').objectStore('kept').getAllKeys(); r.onsuccess = () => res(r.result); });
  db.close();
  return { idb: keys.filter((k) => k.startsWith('fm7/base/')).length, local: Object.keys(localStorage).filter((k) => k.startsWith('fm7/base/')).length };
});
ok(where2.idb === 1 && where2.local === 0, `the copy of the Aktion is kept in IndexedDB, not beside the outbox (${JSON.stringify(where2)})`);
// opened without network: the device starts from its copy and shows what it saw
await mio.page.locator('.start .list-item:has-text("Frühjahr")').waitFor();
await mio.context.setOffline(true);
await mio.page.locator('.start .list-item:has-text("Frühjahr")').click();
await tile(mio.page, 'Gebiete');
await mio.page.locator('.page .list-item:has-text("Nordstadt")').click();
await mio.page.getByText('Hier verteilen').click();
await mio.page.waitForFunction(() => window.__field.all('houses').length > 20, null, { timeout: 15000 });
await mio.page.waitForFunction((k) => window.__field.state('houses', k).s === 1, second, { timeout: 15000 });
ok(true, 'without network the phone opens the Aktion from its copy, with the status it saw');
await mio.context.setOffline(false);
const cached = await mio.page.evaluate(async (name) => {
  const keys = await caches.keys();
  const app = keys.find((k) => k.startsWith('fm-app-'));
  const files = app ? (await (await caches.open(app)).keys()).map((r) => new URL(r.url).pathname) : [];
  const piece = await (await caches.open('fm-pieces')).match(`/v7/pieces/${name}`);
  return { app: !!app, wasm: files.some((f) => f.endsWith('_bg.wasm')), index: files.some((f) => f.endsWith('index.html')), piece: !!piece };
}, PIECE.name);
ok(cached.app && cached.wasm && cached.index, `the app is kept on the device (${JSON.stringify(cached)})`);
ok(cached.piece, 'the piece of map seen is kept on the device');
const last = await mio.page.evaluate(() => JSON.parse(localStorage.getItem('fm7/last') ?? 'null'));
ok(last?.aktion?.name === 'Frühjahr', 'the device remembers the Aktion to go on in without network');
// a Lauf started elsewhere shows on the phone without a reload, and goes when it ends (FEATURES.md B11: Läufe came late or after a reload)
const lauf = { id: `lauf-${Date.now().toString(36)}`, gebiet: 'nordstadt', persons: 2, join: 'team' };
await mio.page.locator('.bench-ring').click();
const started = await call('POST', `/v6/aktionen/${aktion}/push`, { cookie: owner, body: { commands: [command({ t: 'run-start', run: lauf })] } });
ok(started.json.answers?.[0]?.verdict?.t === 'accepted', 'a Lauf is started on another device');
const running = mio.page.locator(':is(.sheet.open, .shell ~ .page)').getByRole('button', { name: 'Lauf ansehen' });
const shown = await running.waitFor({ timeout: 20000 }).then(() => true, () => false);
ok(shown, 'the open page of the Gebiet shows the Lauf at once, without a reload');
await mio.page.keyboard.press('Escape');
// the link to it (FEATURES.md P6): who is in the team marks in it at once, with the app open and without a question, and stays a member; somebody
// new says their name and is a guest, marking as well
// (the member hands it on, on the page of the Lauf)
await mio.page.getByRole('button', { name: 'Fertig' }).click();
await mio.page.locator('.bench').waitFor({ state: 'detached' });
await mio.context.grantPermissions(['clipboard-read', 'clipboard-write']);
await mio.page.evaluate(() => { delete Navigator.prototype.share; });
await tile(mio.page, 'Läufe');
await mio.page.locator('.under .page .list-item').first().click();
await mio.page.locator('.acts button[aria-label="Link teilen"]:enabled').click();
await mio.page.locator('.snackbar.open', { hasText: 'Link kopiert' }).waitFor({ timeout: 10000 }).catch(() => {});
const link = { code: /#code=([A-Z0-9-]+)$/.exec(await mio.page.evaluate(() => navigator.clipboard.readText()))?.[1] };
ok(link.code, 'a member hands on the link to the Lauf in the app');
// (over the list of the Läufe to the map)
await mio.page.locator('.shell ~ .page').getByRole('button', { name: 'Zurück' }).click();
await mio.page.locator('.under .page').getByRole('button', { name: 'Zurück' }).click();
const follows = (page) => page.evaluate((c) => { location.hash = `#code=${c}`; }, link.code);
const rights = (page) => page.evaluate(async () => (await (await fetch('/v6/me')).json()).grants.map((g) => g.role).join());
const inLauf = (page) => page.waitForFunction(() => !!document.querySelector('.bench') && window.__field.all('houses').length > 20, null, { timeout: 20000 }).then(() => true, () => false);
const typed = mio.page.getByRole('searchbox', { name: 'Suchen oder Befehl' });
await typed.fill('Markt');
await follows(mio.page);
ok(await mio.page.locator('.snackbar.open', { hasText: 'Eine Einladung wartet' }).waitFor({ timeout: 10000 }).then(() => true, () => false) && await typed.inputValue() === 'Markt' && !(await mio.page.locator('.bench').count()), 'a link does not take away what is being typed: it waits');
await typed.fill('');
await mio.page.keyboard.press('Escape');
ok(await inLauf(mio.page) && await rights(mio.page) === 'member', `the link leads a member of the team into the Lauf, as a member (${await rights(mio.page)})`);
ok(!(await mio.page.evaluate(() => location.href)).includes('code'), 'and the code does not stay in the address');
const nia = await device(390, 844, { 'fm-basemap': 'off' });
await follows(nia.page);
ok(await nia.page.getByLabel('Einladungscode').inputValue() === link.code, 'on a new phone the link fills in its code');
await nia.page.getByLabel('Dein Name').fill('Nia');
await nia.page.locator('.start-card .btn.filled:has-text("Beitreten")').click();
ok(await inLauf(nia.page) && await rights(nia.page) === 'guest', `and leads a guest into the Lauf with one more tap (${await rights(nia.page)})`);
const { uses } = (await call('GET', `/v6/invites?aktion=${aktion}`, { cookie: owner })).json.invites.find((i) => JSON.stringify(i.scope).includes(lauf.id));
ok(uses === 1, `only the guest took a place (${uses})`);
await mio.page.getByRole('button', { name: 'Fertig' }).click();
await mio.page.locator('.bench').waitFor({ state: 'detached' });
// the same code by hand, from inside the app: over the list of the Läufe
await tile(mio.page, 'Läufe');
await mio.page.locator('.acts').getByRole('button', { name: 'Beitreten' }).click();
await mio.page.getByLabel('Einladungscode').fill(link.code);
if (process.env.SHOTS) await mio.page.waitForTimeout(500).then(() => mio.page.screenshot({ path: `${process.env.SHOTS}/join-page-${mio.page.viewportSize().width}.png` }));
await mio.page.locator('.join-card .btn.filled:has-text("Beitreten")').click();
const typedIn = await inLauf(mio.page);
const stands = (await mio.page.locator('.page, .snackbar.open').allTextContents()).join(' | ');
ok(typedIn && !stands, `a code typed inside the app leads into the Lauf as well, and nothing is left standing (${stands})`);
await mio.page.getByRole('button', { name: 'Fertig' }).click();
await mio.page.locator('.bench').waitFor({ state: 'detached' });
await tile(mio.page, 'Gebiete');
await mio.page.locator('.page .list-item:has-text("Nordstadt")').click();
await running.waitFor();
await call('POST', `/v6/aktionen/${aktion}/push`, { cookie: owner, body: { commands: [command({ t: 'run-end', id: lauf.id })] } });
const gone = await running.waitFor({ state: 'detached', timeout: 20000 }).then(() => true, () => false);
ok(gone, 'and not once it has ended');
for (let i = 0; i < 4 && await mio.page.locator('.page').count(); i++) { await mio.page.keyboard.press('Escape'); await mio.page.waitForTimeout(250); }
const lost = await nia.page.getByText('Du hast keinen Zugang mehr zu dieser Aktion.').waitFor({ timeout: 20000 }).then(() => true, () => false);
ok(lost, 'the guest is out with its end, and is told');
await nia.context.close();
await follows(mio.page);
const over = await mio.page.locator('.snackbar.open', { hasText: 'Diesen Code gibt es nicht, oder er ist abgelaufen.' }).waitFor({ timeout: 10000 }).then(() => true, () => false);
ok(over && !(await mio.page.locator('.bench').count()), 'its link leads nowhere then, and says so');
// back to the Gebiet on their own: only an open one is in the copy the start without network rests on (6.)
await tile(mio.page, 'Gebiete');
await mio.page.locator('.page .list-item:has-text("Nordstadt")').click();
await mio.page.getByText('Hier verteilen').click();
await mio.page.waitForFunction((k) => window.__field.state('houses', k).s === 1, second, { timeout: 20000 });
// (both were refused on purpose)
const refusals = [`403 /v6/aktionen/${aktion}/snapshot`, '404 /v6/invites/redeem'];
errors.splice(0, errors.length, ...errors.filter((e) => !refusals.includes(e)));
// the diagnostics of a real Aktion (FEATURES.md P1): "Jetzt abgleichen" opens the live channel anew; the network part times each route as a
// template, with no id of the Aktion in it
// (by the command: he goes on marking, and what a device holds without network is the Gebiet that was open)
await mio.page.getByRole('searchbox', { name: 'Suchen oder Befehl' }).click();
await mio.page.locator('.hits').getByRole('button', { name: 'Einstellungen' }).click();
await mio.page.getByRole('button', { name: 'Jetzt abgleichen' }).click();
await mio.page.waitForTimeout(1500);
await mio.page.getByRole('button', { name: 'Diagnose' }).click();
await mio.page.locator('.diag').waitFor();
await mio.page.locator('.diag-tabs').getByRole('tab', { name: 'Sync' }).click();
const opened = Number((/sync\.live\.open(\d+)/.exec(await mio.page.locator('.diag').textContent()) || [])[1] || 0);
ok(opened >= 2, `"Jetzt abgleichen" opens the live channel anew (${opened}× open)`);
await mio.page.locator('.diag-tabs').getByRole('tab', { name: 'Netz' }).click();
const netText = await mio.page.locator('.diag').textContent();
ok(/net\.(GET|POST|PUT) \/v\d+\/[a-z]+\/:id/.test(netText) && !netText.includes(aktion), `the network part times the routes as templates, without the id of the Aktion (${netText.includes(aktion) ? 'id found' : 'no id'})`);
await mio.page.keyboard.press('Escape');
await mio.page.waitForTimeout(300);

// a code typed inside the app (`Place::Join`) without a Lauf: for the open Aktion it says that one is in; for no single one it leads to the list
// of all, but not over something begun
const typeCode = async (page, code) => {
  await page.getByRole('searchbox', { name: 'Suchen oder Befehl' }).fill('Beitreten');
  await page.locator('.hits .list-item', { hasText: 'Beitreten' }).first().click();
  await page.getByLabel('Einladungscode').fill(code);
  if (process.env.SHOTS) await page.waitForTimeout(500); // the page has come in
  if (process.env.SHOTS) await page.screenshot({ path: `${process.env.SHOTS}/join-page-${page.viewportSize().width}.png` });
  await page.locator('.join-card .btn.filled:has-text("Beitreten")').click();
};
const codeFor = async (scope) => (await call('POST', '/v6/invites', { body: { role: 'viewer', scope }, cookie: owner })).json.code;
await typeCode(lea.page, await codeFor({ kind: 'aktion', org, aktion }));
ok(await lea.page.getByText('Du bist dabei.').waitFor({ timeout: 10000 }).then(() => true, () => false) && !(await lea.page.getByLabel('Einladungscode').count()), 'a code for the open Aktion says that one is in, and its page closes');
// another Aktion: right into it, its own field with the code does not hold it up
const { aktion: autumn } = (await call('POST', '/v6/aktionen', { body: { org_id: org, name: 'Herbst' }, cookie: owner })).json;
await typeCode(lea.page, await codeFor({ kind: 'aktion', org, aktion: autumn.id }));
const inAutumn = await lea.page.waitForFunction(() => !document.querySelector('.start, .join-card') && !!document.querySelector('.top .searchbar'), null, { timeout: 10000 }).then(() => true, () => false);
await lea.page.getByRole('searchbox', { name: 'Suchen oder Befehl' }).fill('Nordstadt');
await lea.page.waitForTimeout(500);
ok(inAutumn && !(await lea.page.locator('.hits .list-item', { hasText: 'Nordstadt' }).count()) && !(await lea.page.locator('.snackbar.open').count()), 'a code for another Aktion leads right into it');
ok(!(await lea.page.locator('.note.open').count()), 'and what was said in the one before is not said again');
await lea.page.getByRole('searchbox', { name: 'Suchen oder Befehl' }).fill('Aktion verlassen');
await lea.page.locator('.hits .list-item', { hasText: 'Aktion verlassen' }).first().click();
await lea.page.locator('.start .list-item:has-text("Frühjahr")').click();
await lea.page.getByRole('searchbox', { name: 'Suchen oder Befehl' }).waitFor();
await lea.page.getByRole('searchbox', { name: 'Suchen oder Befehl' }).fill('Neues Gebiet');
await lea.page.locator('.hits .list-item', { hasText: 'Neues Gebiet' }).first().click();
await lea.page.mouse.click(900, 400);
await typeCode(lea.page, await codeFor({ kind: 'organisation', org }));
const heldUp = lea.page.locator('.snackbar.open', { hasText: 'Eine Einladung wartet' });
ok(await heldUp.waitFor({ timeout: 10000 }).then(() => true, () => false) && (await lea.page.locator('.bench-count').textContent()).trim() === '1', 'a code for no single Aktion does not take away the drawing');
// another code that can go on takes its place: the message of the first goes too, its button would do nothing any more
await typeCode(lea.page, await codeFor({ kind: 'aktion', org, aktion }));
// (well before the seconds after which a message goes by itself)
const cleared = await heldUp.waitFor({ state: 'detached', timeout: 3000 }).then(() => true, () => false);
const said = await lea.page.locator('.note.open', { hasText: 'Du bist dabei.' }).waitFor({ timeout: 2000 }).then(() => true, () => false);
ok(cleared && said && (await lea.page.locator('.bench-count').textContent()).trim() === '1', `a second code that goes on takes the message of the waiting one away, and the drawing stays (${cleared}, ${said})`);
await typeCode(lea.page, await codeFor({ kind: 'organisation', org }));
await heldUp.waitFor();
await heldUp.getByRole('button', { name: 'Öffnen' }).click();
ok(await lea.page.locator('.start .list-item:has-text("Frühjahr")').waitFor({ timeout: 10000 }).then(() => true, () => false), 'and leads to the list of all when the person says so');
await lea.page.locator('.start .list-item:has-text("Frühjahr")').click();
await lea.page.getByRole('searchbox', { name: 'Suchen oder Befehl' }).waitFor();

// renaming the Aktion, on its page (FEATURES.md P3), and back
const renameTo = async (name) => {
  await lea.page.getByRole('button', { name: 'Einstellungen' }).first().click();
  await lea.page.getByRole('button', { name: 'Aktion', exact: true }).click();
  await lea.page.locator('.sheet.open').getByLabel('Name').fill(name);
  await lea.page.locator('.sheet.open').getByRole('button', { name: 'Speichern', exact: true }).click();
  // saved: nothing is left to save
  await lea.page.locator('.sheet.open').getByRole('button', { name: 'Speichern', exact: true }).waitFor({ state: 'detached', timeout: 8000 });
  await lea.page.locator('.sheet.open').getByRole('button', { name: 'Zurück' }).click();
  const account = lea.page.getByRole('region', { name: 'Konto' });
  // the name the person signed in with (the device itself knows only an id)
  assert.equal(await account.locator('.list-headline').first().textContent(), 'Lea');
  const shown = await account.locator('.list-support').textContent();
  await lea.page.keyboard.press('Escape');
  return shown.split(' · ')[1];
};
ok(await renameTo('Frühling') === 'Frühling', 'the Aktion is renamed, and the settings say so');
const listed = (await call('GET', '/v6/aktionen', { cookie: owner })).json.aktionen.find((a) => a.id === aktion)?.name;
ok(listed === 'Frühling', `and the directory has the new name (${listed})`);
await renameTo('Frühjahr');
// a task planned on that page reaches the server, and the other task goes on
await lea.page.getByRole('button', { name: 'Einstellungen' }).first().click();
ok(await lea.page.getByRole('switch', { name: 'Straßenkarte' }).count() === 1, 'the street map can be switched in a real Aktion');
await lea.page.getByRole('button', { name: 'Aktion', exact: true }).click();
await lea.page.getByRole('radiogroup', { name: 'Einsammeln' }).getByRole('radio', { name: 'Geplant' }).click();
await lea.page.locator('.sheet.open').getByRole('button', { name: 'Speichern', exact: true }).click();
const frame = async () => (await call('GET', `/v6/aktionen/${aktion}/snapshot`, { cookie: owner })).json.world.rahmen;
await until('the task at the server', async () => (await frame())?.einsammeln.stand === 'geplant');
ok((await frame()).verteilen.stand === 'laeuft', 'a task is planned, the other goes on');
await lea.page.keyboard.press('Escape');
await lea.page.keyboard.press('Escape');

// an invitation renamed from the team list (FEATURES.md P5): the directory keeps the new name
const named = await call('POST', '/v6/invites', { body: { role: 'viewer', scope: { kind: 'gruppe', org, aktion, gruppe: 'nord' }, label: 'Flur' }, cookie: owner });
if (await lea.page.locator('.panel').count()) await lea.page.getByRole('button', { name: 'Team', exact: true }).click();
await lea.page.getByRole('button', { name: 'Team', exact: true }).click();
const flur = lea.page.locator('ul[aria-label="Offene Einladungen"] .list-item', { hasText: 'Flur' });
await flur.waitFor({ timeout: 8000 });
await flur.getByRole('button', { name: /^Einladung ändern/ }).click();
await lea.page.locator('.dialog.open').getByLabel('Name').fill('Treppenhaus');
await lea.page.locator('.dialog.open').getByRole('button', { name: 'Speichern' }).click();
await sleep(1200);
const renamed = (await call('GET', `/v6/invites?aktion=${aktion}`, { cookie: owner })).json.invites.find((i) => i.id === named.json.invite.id)?.label;
ok(renamed === 'Treppenhaus', `an invitation renamed from the team list, kept by the directory (${renamed})`);
ok(await lea.page.locator('ul[aria-label="Offene Einladungen"] .list-item', { hasText: 'Treppenhaus' }).count() === 1, 'and the list shows it');

// an invitation made in the app as it is offered, without a name (FEATURES.md P5): its code lets somebody in, and it can be made to hold longer
await lea.page.locator('.panel').getByRole('button', { name: 'Einladen' }).click();
await lea.page.getByRole('button', { name: 'QR-Code zeigen' }).click();
const ofApp = await lea.page.locator('.invite-code').textContent({ timeout: 8000 });
for (let i = 0; i < 2; i++) await lea.page.keyboard.press('Escape');
const letIn = await call('POST', '/v6/invites/redeem', { body: { code: ofApp, display_name: 'Ole' } });
ok(letIn.status === 200, `an invitation made in the app lets somebody in (${letIn.status})`);
const longest = async () => Math.max(...(await call('GET', `/v6/invites?aktion=${aktion}`, { cookie: owner })).json.invites.filter((i) => i.role === 'member').map((i) => i.not_after));
const week = await longest();
await lea.page.getByRole('button', { name: 'Einladung ändern: Mitglied', exact: true }).first().click();
await lea.page.locator('.dialog.open').getByRole('radio', { name: '4 Wochen' }).click();
await lea.page.locator('.dialog.open').getByRole('button', { name: 'Speichern' }).click();
await until('the invitation without a name to hold longer', async () => (await longest()) > week + 20 * 24 * 3600 * 1000);
ok(true, 'and is made to hold longer without giving it a name');

// the Abhol-Link (FEATURES.md P9b): the app shows the one the directory keeps, on whatever device it was first asked for
const theOne = (await call('POST', `/v6/aktionen/${aktion}/abhollink`, { body: {}, cookie: owner })).json.abhollink.code;
await lea.page.locator('.panel').getByRole('button', { name: 'Einladen' }).click();
await lea.page.getByRole('radio', { name: 'Helfer' }).click();
await lea.page.getByRole('button', { name: 'QR-Code zeigen' }).click();
const abholen = await lea.page.locator('.invite-code').textContent({ timeout: 8000 });
ok(abholen === theOne, 'the Abhol-Link is the one the directory keeps');
for (let i = 0; i < 2; i++) await lea.page.keyboard.press('Escape');

// the street map of a new Gebiet, made on this device (as v5; on the owner's phone, 2026-11-30, the one Overpass server answered 502, no
// map was made and nothing was said): our own server never answers whether its cell is prepared, the first map server answers 502, the next
// one gives the data; under the search bar the Gebiet is named as one without a map, "Kartendaten laden" makes it and the step shows
// meanwhile; then its houses are there
let hung = 0;
await lea.context.route(/\/v7\/karte\//, () => { hung++; });
const asked = [];
const atOnce = { source: [0, 0], up: [0, 0] }; // now, most
const busy = async (what, work) => { const c = atOnce[what]; c[0]++; c[1] = Math.max(...c); try { return await work(); } finally { c[0]--; } };
await lea.context.route(/\/api\/interpreter/, (route) => busy('source', async () => {
  const host = new URL(route.request().url()).hostname;
  asked.push(host);
  const cors = { 'access-control-allow-origin': '*' };
  if (host === 'overpass-api.de') return route.fulfill({ status: 502, body: 'Bad Gateway', headers: cors });
  const query = decodeURIComponent((route.request().postData() || '').replace(/^data=/, ''));
  const box = /\((-?[\d.]+),(-?[\d.]+),(-?[\d.]+),(-?[\d.]+)\)/.exec(query);
  await sleep(1500);
  return route.fulfill({ status: 200, body: execFileSync(process.env.OVERPASS_BIN, box.slice(1, 5), { maxBuffer: 256 * 1024 * 1024 }), headers: { ...cors, 'content-type': 'application/json' } });
}));
const added = await call('POST', `/v6/aktionen/${aktion}/push`, { cookie: owner, body: { commands: [
  command({ t: 'gebiet', gebiet: { id: 'neubau', art: 'austeilen', gruppe: 'nord', name: 'Neubau', ring: PIECE.beside, base_rev: 0 } }),
] } });
ok(added.json.answers.every((a) => a.verdict.t === 'accepted'), 'a Gebiet without a map');
const mapStatus = lea.page.locator('.map-status');
await mapStatus.locator('.map-job', { hasText: 'Ohne Karte' }).waitFor({ timeout: 15000 });
ok(/Neubau/.test(await mapStatus.textContent()), 'it is named under the search bar as one without a map');
await mapStatus.getByRole('button', { name: 'Kartendaten laden' }).click();
await mapStatus.locator('.map-job .progress').waitFor({ timeout: 5000 });
// the first server refuses at once, the next one takes its time: the step names it, or what comes after it
const STEP = /Kartendaten laden · lz4\.overpass-api\.de|Straßen berechnen|Hochladen|Häuser zählen/;
let step = '';
await until('the step to show', async () => { step = await mapStatus.textContent(); return /Neubau/.test(step) && STEP.test(step); }, 25000);
ok(hung === 1, `what does not answer is given up, once for a whole list (${hung})`);
ok(true, `the step shows while it is made (${step})`);
let ready = '';
await until('the map of the Neubau', async () => {
  ready = await lea.page.evaluate(() => [...document.querySelectorAll('.note.open, .bench-flash.quiet')].map((n) => n.textContent).join(' ')) || ready;
  return /Karte bereit · Neubau · \d+ Häuser/.test(ready) && (await mapStatus.locator('.map-job').count()) === 0;
}, 30000);
ok(Number(/(\d+) Häuser/.exec(ready)[1]) > 0, `made, with its houses (${ready})`);
ok(asked[0] === 'overpass-api.de' && asked[1] === 'lz4.overpass-api.de', `the next server is asked when one fails (${asked.join(', ')})`);
await lea.context.unroute(/\/v7\/karte\//);
// where somebody prepared the map, it comes from our own server and the map source is not asked
const askedBefore = asked.length;
const PREPARED = JSON.parse(process.env.SHELF);
const old = await call('POST', `/v6/aktionen/${aktion}/push`, { cookie: owner, body: { commands: [
  command({ t: 'gebiet', gebiet: { id: 'altbau', art: 'austeilen', gruppe: 'nord', name: 'Altbau', ring: PREPARED.ring, base_rev: 0 } }),
] } });
ok(old.json.answers.every((a) => a.verdict.t === 'accepted'), 'a Gebiet where the map is prepared');
await mapStatus.locator('.map-job', { hasText: 'Altbau' }).waitFor({ timeout: 15000 });
await mapStatus.getByRole('button', { name: 'Kartendaten laden' }).click();
await until('the map of the Altbau', async () => {
  ready = await lea.page.evaluate(() => [...document.querySelectorAll('.note.open, .bench-flash.quiet')].map((n) => n.textContent).join(' ')) || ready;
  return /Karte bereit · Altbau · \d+ Häuser/.test(ready) && (await mapStatus.locator('.map-job').count()) === 0;
}, 30000);
ok(Number(/Altbau · (\d+) Häuser/.exec(ready)[1]) > 0 && asked.length === askedBefore, `prepared: its houses are there without the map source (${ready})`);
// across the border of two cells
const across = await call('POST', `/v6/aktionen/${aktion}/push`, { cookie: owner, body: { commands: [
  command({ t: 'gebiet', gebiet: { id: 'grenzhof', art: 'austeilen', gruppe: 'nord', name: 'Grenzhof', ring: PREPARED.wide[0], base_rev: 0 } }),
] } });
ok(across.json.answers.every((a) => a.verdict.t === 'accepted'), 'a Gebiet across the border of two cells');
const grenzhof = mapStatus.locator('.map-job', { hasText: 'Grenzhof' });
await grenzhof.waitFor({ timeout: 15000 });
// one part is prepared, but no more maps may be uploaded today; the other part is being fetched from the map source: that is given up
const givenUp = [];
const onGivenUp = (r) => { if (r.url().includes('/api/interpreter')) givenUp.push(r.failure()?.errorText); };
lea.page.on('requestfailed', onGivenUp);
let pieces = 0;
await lea.context.route(/\/v7\/karte\/s\//, (route) => (pieces++ === 0 ? route.continue() : route.fulfill({ status: 404, body: '' })));
await lea.context.route(/\/v7\/pieces\//, async (route) => { await sleep(700); await route.fulfill({ status: 429, body: '' }); });
await mapStatus.getByRole('button', { name: 'Kartendaten laden' }).click();
await mapStatus.locator('.map-job.failed', { hasText: 'Für heute sind genug Karten' }).waitFor({ timeout: 15000 });
await until('the request to the map source is given up', () => givenUp.length === 1, 1000);
ok(asked.length === askedBefore + 2 && givenUp[0] === 'net::ERR_ABORTED', `a map that fails leaves no request at the map source (${givenUp.join(', ')})`);
lea.page.off('requestfailed', onGivenUp);
errors.splice(0, errors.length, ...errors.filter((e) => !/^(404 \/v7\/karte\/s\/|429 \/v7\/pieces\/)/.test(e))); // the two answers given on purpose
await lea.context.unroute(/\/v7\/pieces\//);
await lea.context.unroute(/\/v7\/karte\/s\//);
const askedFirst = asked.length;
// the list comes but its pieces do not: one wait for the whole Gebiet, since its parts are asked for at once, then the map source, one part
// after the other
let silent = 0;
await lea.context.route(/\/v7\/karte\/s\//, () => { silent++; });
await grenzhof.getByRole('button', { name: 'Noch einmal' }).click();
await until('the map of the Grenzhof', async () => {
  ready = await lea.page.evaluate(() => [...document.querySelectorAll('.note.open, .bench-flash.quiet')].map((n) => n.textContent).join(' ')) || ready;
  return /Karte bereit · Grenzhof · \d+ Häuser/.test(ready) && (await mapStatus.locator('.map-job').count()) === 0;
}, 60000);
ok(silent === 2 && asked.length > askedFirst + 1, `both parts are asked for at once (${silent}), and the map source gives them`);
ok(atOnce.source[1] === 1, `the map source is asked for one part at a time (${atOnce.source[1]})`);
await lea.context.unroute(/\/v7\/karte\/s\//);
// both prepared: they go up at once as well, and each is pinned to its cell although the second is up first
const cellsOf = {};
const onList = async (r) => { if (r.url().includes('/v7/karte/b/') && r.ok()) Object.assign(cellsOf, (await r.json()).cells); };
lea.page.on('response', onList);
const askedThen = asked.length;
await lea.context.route(/\/v7\/pieces\//, (route) => busy('up', async () => {
  await sleep(route.request().url().endsWith(cellsOf[PREPARED.first].name) ? 1200 : 400);
  await route.continue();
}));
const twin = await call('POST', `/v6/aktionen/${aktion}/push`, { cookie: owner, body: { commands: [
  command({ t: 'gebiet', gebiet: { id: 'doppelhof', art: 'austeilen', gruppe: 'nord', name: 'Doppelhof', ring: PREPARED.wide[1], base_rev: 0 } }),
] } });
ok(twin.json.answers.every((a) => a.verdict.t === 'accepted'), 'another one across that border, beside it');
await mapStatus.locator('.map-job', { hasText: 'Doppelhof' }).waitFor({ timeout: 15000 });
await mapStatus.getByRole('button', { name: 'Kartendaten laden' }).click();
await until('the map of the Doppelhof', async () => {
  ready = await lea.page.evaluate(() => [...document.querySelectorAll('.note.open, .bench-flash.quiet')].map((n) => n.textContent).join(' ')) || ready;
  return /Karte bereit · Doppelhof · \d+ Häuser/.test(ready) && (await mapStatus.locator('.map-job').count()) === 0;
}, 30000);
ok(atOnce.up[1] === 2 && asked.length === askedThen, `prepared in two parts: they go up at once, without the map source (${atOnce.up[1]})`);
lea.page.off('response', onList);
const pinsOf = async (id) => (await call('GET', `/v6/aktionen/${aktion}/snapshot`, { cookie: owner })).json.world.gebiete[id]?.value.map?.pins ?? [];
await until('the pins of the Doppelhof at the server', async () => (await pinsOf('doppelhof')).length === 2);
ok((await pinsOf('doppelhof')).every((p) => cellsOf[`${p.cell.x}_${p.cell.y}`]?.name === p.name), 'each cell has its own piece');
await lea.context.unroute(/\/v7\/pieces\//);
await lea.context.unroute(/\/api\/interpreter/);
// and what pinned it is at the server: nothing of hers waits in this Aktion
const waitingOf = () => lea.page.evaluate((a) => {
  const k = Object.keys(localStorage).find((x) => x.startsWith('fm7/out/') && x.endsWith(`/${a}`));
  const o = k ? JSON.parse(localStorage.getItem(k)) : {};
  const marks = Object.values(o.marks ?? {}).reduce((n, m) => n + Object.keys(m).length, 0);
  return { marks, notes: Object.keys(o.notes ?? {}).length, queue: (o.queue ?? []).map((c) => c.body?.t), inflight: (o.inflight ?? []).map((c) => c.body?.t), settling: (o.settling ?? []).length, what: (o.settling ?? []).map(([at, c]) => `${c.body?.t}@${at}`) };
}, aktion);
let waits = await waitingOf();
for (let i = 0; i < 100 && (waits.marks + waits.notes + waits.queue.length + waits.inflight.length + waits.settling) > 0; i++) { await sleep(150); waits = await waitingOf(); }
if (waits.marks + waits.notes + waits.queue.length + waits.inflight.length + waits.settling > 0) {
  const told = JSON.parse(await lea.page.evaluate(() => window.__fmDiag()));
  console.log('her log:', JSON.stringify(told.events.filter((e) => ['sync', 'net', 'map', 'page'].includes(e.area)).slice(-30)));
  console.log('her sync:', JSON.stringify(told.probes?.sync), JSON.stringify(waits.what));
}
ok(waits.marks + waits.notes + waits.queue.length + waits.inflight.length + waits.settling === 0, `the map pinned is at the server, nothing of hers waits (${JSON.stringify(waits)})`);

// a Gebiet drawn here and worked in at once, before the server has it: what is marked stays to be seen when the server has confirmed it
// (drawn north of the others, where the made-up place has houses too)
const [south, north, west] = [Math.min(...PIECE.ring.map((p) => p[1])), Math.max(...PIECE.ring.map((p) => p[1])), Math.min(...PIECE.ring.map((p) => p[0]))];
if (await lea.page.getByRole('button', { name: 'Fertig' }).isVisible()) await lea.page.getByRole('button', { name: 'Fertig' }).click();
await lea.page.evaluate((c) => window.__fmMap.jumpTo({ center: c, zoom: 17 }), [west, north + 2 * (north - south)]);
await sleep(800);
await lea.page.getByRole('button', { name: 'Markieren' }).click();
await lea.page.locator('.marker-card').getByRole('button', { name: 'Neues Gebiet zeichnen' }).click();
await lea.page.waitForSelector('.bench');
const sheet = await lea.page.evaluate(() => { const c = window.__fmMap.getContainer().getBoundingClientRect(); return [c.x + c.width / 2, c.y + c.height / 2]; });
for (const [dx, dy] of [[-160, -160], [160, -160], [160, 160], [-160, 160]]) { await lea.page.mouse.click(sheet[0] + dx, sheet[1] + dy); await sleep(150); }
await lea.page.getByRole('button', { name: 'Fertig' }).click();
await lea.page.getByLabel('Name des Gebiets').fill('Gezeichnet');
await lea.page.getByRole('region', { name: 'Neues Gebiet' }).getByRole('button', { name: 'Speichern' }).click();
await lea.page.waitForFunction(() => /Gebiet angelegt( ·|,)/.test(document.querySelector('.note.open, .bench-flash.quiet')?.textContent ?? ''), null, { timeout: 30000 });
await lea.page.waitForFunction(() => window.__field.all('houses').length > 3, null, { timeout: 15000 });
await sleep(800);
const drawn = await lea.page.evaluate(() => {
  const m = window.__fmMap; const c = m.getContainer().getBoundingClientRect();
  return window.__field.all('houses').filter((f) => !f.s).map((f) => {
    const r = f.geometry.coordinates[0]; const p = m.project([(r[0][0] + r[2][0]) / 2, (r[0][1] + r[2][1]) / 2]);
    return { key: f.key, x: c.x + p.x, y: c.y + p.y };
  // (only one that nothing lies on: a tap there reaches the map)
  }).filter((h) => document.elementFromPoint(h.x, h.y)?.tagName === 'CANVAS').slice(0, 2);
});
ok(drawn.length === 2, `two open houses in the drawn Gebiet (${drawn.length})`);
for (const h of drawn) {
  await lea.page.mouse.click(h.x, h.y);
  await lea.page.waitForFunction((k) => window.__field.state('houses', k).s === 1, h.key);
}
await until('the drawn Gebiet and its marks to be sent', async () => { const w = await waitingOf(); return w.marks + w.notes + w.queue.length + w.inflight.length + w.settling === 0; }, 30000);
// two beats of 4 s more
await sleep(9000);
const states = await Promise.all(drawn.map((h) => houseState(lea.page, h.key)));
ok(states.every((s) => s === 1), `marked in a Gebiet just drawn, and still to be seen once the server has it (${states})`);
await lea.page.getByRole('button', { name: 'Fertig' }).click();
await lea.page.locator('.bench').waitFor({ state: 'detached' });
await lea.context.unroute(/\/api\/interpreter/);

// 5. a passkey: added on the desktop, then signing in without a password
const cdp = await lea.context.newCDPSession(lea.page);
await cdp.send('WebAuthn.enable');
await cdp.send('WebAuthn.addVirtualAuthenticator', { options: { protocol: 'ctap2', transport: 'internal', hasResidentKey: true, hasUserVerification: true, isUserVerified: true, automaticPresenceSimulation: true } });
await lea.page.getByRole('button', { name: 'Konto und Einstellungen' }).click();
await lea.page.getByRole('button', { name: 'Passkey anlegen' }).click();
await lea.page.waitForFunction(() => document.querySelector('.note.open, .bench-flash.quiet')?.textContent.includes('Passkey angelegt'), null, { timeout: 15000 });
ok(true, 'a passkey is added');
await lea.page.getByText('Andere Aktion wählen').click();
// signing out on a shared device: an edit that is not at the server yet is asked about, then everything of hers leaves the device
const leaId = await lea.page.evaluate(() => Object.keys(localStorage).find((k) => k.startsWith('fm7/out/')).split('/')[2]);
// gathered or already sent and not answered: both count as unsent (fm-app core/store.rs `unsent`); which one it was depends on whether a
// beat passed before the outbox was read, so take either
const unsent = kept.find((o) => Object.values(o.marks ?? {}).some((m) => Object.keys(m).length > 0) || (o.inflight ?? []).length > 0);
ok(unsent, 'an outbox with an unsent edit to sign out with');
await lea.page.evaluate(([id, out]) => localStorage.setItem(`fm7/out/${id}/a_other`, JSON.stringify(out)), [leaId, unsent]);
await lea.page.getByRole('button', { name: 'Abmelden', exact: true }).click();
await lea.page.locator('.dialog.open').getByText('Noch nicht gesendet').waitFor();
const asks = await lea.page.locator('.dialog.open').textContent();
ok(/Eine Änderung ist noch nicht beim Server/.test(asks), `signing out with an unsent edit asks first (${asks})`);
await lea.page.locator('.dialog.open').getByRole('button', { name: 'Abbrechen' }).click();
ok(await lea.page.getByRole('button', { name: 'Abmelden', exact: true }).isVisible() && await lea.page.evaluate((id) => !!localStorage.getItem(`fm7/out/${id}/a_other`), leaId), 'cancelled: still signed in, nothing deleted');
// the log on the device: every line with its time
const logged = () => lea.page.evaluate(() => new Promise((res) => {
  indexedDB.open('fm7').onsuccess = (e) => {
    const r = e.target.result.transaction('kept').objectStore('kept').getAll(IDBKeyRange.bound('log/', 'log0'));
    r.onsuccess = () => { e.target.result.close(); res([...`${r.result.join('')}${localStorage.getItem('fm-diag-tail')}`.matchAll(/"t":(\d+)/g)].map((m) => Number(m[1]))); };
  };
}));
await lea.page.evaluate(() => dispatchEvent(new Event('pagehide')));
await lea.page.waitForFunction(() => localStorage.getItem('fm-diag-tail') === '');
const signingOut = await lea.page.evaluate(() => Date.now());
ok((await logged()).some((t) => t < signingOut), 'the device keeps a log');
await lea.page.getByRole('button', { name: 'Abmelden', exact: true }).click();
await lea.page.locator('.dialog.open').getByRole('button', { name: 'Trotzdem abmelden' }).click();
await lea.page.getByText('Mit Passkey anmelden').waitFor();
const left = await lea.page.evaluate(async (id) => {
  const db = await new Promise((res) => { const r = indexedDB.open('fm7'); r.onsuccess = () => res(r.result); });
  const keys = await new Promise((res) => { const r = db.transaction('kept').objectStore('kept').getAllKeys(); r.onsuccess = () => res(r.result); });
  db.close();
  return { local: Object.keys(localStorage).filter((k) => k.includes(`/${id}/`)), idb: keys.filter((k) => k.includes(`/${id}/`)), last: localStorage.getItem('fm7/last') };
}, leaId);
ok(left.local.length === 0 && left.idb.length === 0 && left.last === null, `signed out: nothing of hers is left on the device (${JSON.stringify(left)})`);
await lea.page.evaluate(() => dispatchEvent(new Event('pagehide')));
await lea.page.waitForTimeout(300);
ok((await logged()).every((t) => t >= signingOut), 'nor of the log before');
await lea.page.getByText('Mit Passkey anmelden').click();
await lea.page.locator('.start .list-item:has-text("Frühjahr")').waitFor({ timeout: 15000 });
ok(true, 'signed in again with the passkey, no password');

ok(errors.length === 0, `no errors in the pages: ${errors.slice(0, 3).join(' | ')}`);

// signed out elsewhere (a lost phone): the open app hears it at once, though the server no longer answers it
await lea.page.locator('.start .list-item:has-text("Frühjahr")').click();
await lea.page.getByRole('searchbox', { name: 'Suchen oder Befehl' }).waitFor();
await sleep(2000);
// (the page itself asks, past the app: the browser hands its cookie to nobody else)
const ended = () => lea.page.evaluate(async () => [(await fetch('/v6/session/logout', { method: 'POST', headers: { 'content-type': 'application/json' }, body: '{}' })).status, (await fetch('/v6/me')).status]);
ok(String(await ended()) === '200,401', 'her session ends');
await lea.page.getByText('Du hast keinen Zugang mehr zu dieser Aktion.').waitFor({ timeout: 10000 });
ok(true, 'and the open app says so');

// 6. a real start without network: the server is gone (not an emulation), the phone reloads, the service worker brings the app, the
// device goes on in its Aktion from its copy, shows what it saw and keeps a new edit
process.kill(-Number(process.env.SERVER_PGID), 'SIGTERM');
await until('the server is gone', async () => { try { await fetch(base + '/'); return false; } catch { return true; } });
const before = errors.length;
await mio.page.reload();
await mio.page.waitForSelector('#splash', { state: 'detached', timeout: 20000 });
await mio.page.getByRole('button', { name: /Weiter in Frühjahr/ }).click({ timeout: 20000 });
ok(true, 'without a server the app starts from the device and offers to go on in the last Aktion');
await tile(mio.page, 'Gebiete');
await mio.page.locator('.page .list-item:has-text("Nordstadt")').click();
await mio.page.getByText('Hier verteilen').click();
await mio.page.waitForFunction(() => window.__field.all('houses').length > 20, null, { timeout: 20000 });
await mio.page.waitForFunction((k) => window.__field.state('houses', k).s === 1, second, { timeout: 15000 });
ok(true, 'the houses come from the device, with the status it saw');
const third = await mio.page.evaluate(([a, b]) => {
  const m = window.__fmMap;
  const f = window.__field.all('houses').find((x) => ![a, b].includes(x.key) && !x.s);
  const r = f.geometry.coordinates[0];
  m.jumpTo({ center: [(r[0][0] + r[2][0]) / 2, (r[0][1] + r[2][1]) / 2], zoom: 17.5 });
  return f.key;
}, [target.key, second]);
await sleep(600);
const vp2 = mio.page.viewportSize();
await mio.page.mouse.click(vp2.width / 2, vp2.height / 2);
await mio.page.waitForFunction((k) => window.__field.state('houses', k).s === 1, third);
const waiting = await mio.page.evaluate(() => Object.keys(localStorage).filter((x) => x.startsWith('fm7/out/')).map((x) => localStorage.getItem(x)).join());
ok(new Set(waiting.match(/"h:[^"]+"/g)).size === 1, 'a mark made without a server is shown and kept in the outbox');
// a Lauf begun without a server, and the app is closed in between: its person is where they were, marking in it (Lauf and place are on the device)
await mio.page.getByRole('button', { name: 'Fertig' }).click();
await mio.page.locator('.bench').waitFor({ state: 'detached' });
await tile(mio.page, 'Gebiete');
await mio.page.locator('.page .list-item:has-text("Nordstadt")').click();
await mio.page.locator(':is(.sheet.open, .shell ~ .page)').getByRole('button', { name: 'Lauf starten' }).click();
await mio.page.locator(':is(.sheet.open, .shell ~ .page) .title-s:has-text("Wer darf mitmachen?")').waitFor();
await mio.page.locator(':is(.sheet.open, .shell ~ .page)').getByRole('button', { name: 'Lauf starten' }).click();
await mio.page.waitForSelector('.bench');
await mio.page.reload();
await mio.page.getByRole('button', { name: /Weiter in Frühjahr/ }).click({ timeout: 20000 });
ok(await mio.page.waitForSelector('.bench', { timeout: 20000 }).then(() => true, () => false), 'a Lauf begun without a server goes on after a restart, marking in its Gebiet');
ok(errors.slice(before).filter((e) => !/^\d{3} /.test(e)).length === 0, `no faults without a server: ${errors.slice(before).join(' | ')}`);
await browser.close();
console.log(`app flow: ${checks} checks passed`);
