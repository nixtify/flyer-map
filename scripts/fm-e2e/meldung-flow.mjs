// Reporting a problem, against the real server on workerd (run by scripts/fm-edge-local.sh): somebody whose app is full of names, places and
// secrets reports, also without the network; who manages the Aktion reads it, and none of all that is in the log that came along.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { audit } from './audit.mjs';

const { chromium } = createRequire(import.meta.url)('playwright');
const base = process.env.BASE;
const pageBase = base.replace('127.0.0.1', 'localhost');
const PIECE = JSON.parse(process.env.PIECE);
const SHOTS = process.env.SHOTS;
let checks = 0;
const ok = (c, what) => { checks++; assert.ok(c, what); };
const is = (a, b, what) => { checks++; assert.deepEqual(a, b, what); };
async function until(what, test, ms = 15000) {
  const end = Date.now() + ms;
  for (;;) {
    const got = await test();
    if (got) return got;
    if (Date.now() > end) assert.fail(`timed out waiting for ${what}`);
    await new Promise((r) => setTimeout(r, 100));
  }
}
async function call(method, path, { body, raw, cookie, key } = {}) {
  const headers = { origin: base, ...(cookie && { cookie }), ...(key && { 'x-setup-key': key }), ...(body && { 'content-type': 'application/json' }) };
  const res = await fetch(base + path, { method, headers, body: raw ?? (body && JSON.stringify(body)) });
  const text = await res.text();
  let json = null; try { json = JSON.parse(text); } catch { /* none */ }
  return { status: res.status, json, cookie: res.headers.get('set-cookie')?.split(';')[0] };
}

// 1. an Aktion in which everything has a word that appears nowhere else
const SECRET = {
  org: 'Quastenverein', leitung: 'Wendelgard Leitung', handle: 'wendelgard', password: 'Purpurkrokodil-4711', aktion: 'Zimtaktion', gruppe: 'Mooslauch',
  gebiet: 'Distelwinkel', person: 'Balduin Knorrhahn', suche: 'Fliederbuschgasse 17', notiz: 'Hintereingang Krummsäbel', fehler: 'Zwiebelfisch', text: 'Rumpelpumpel',
};
// the streets of the made-up town (fm-maps, made_up.rs)
const STREETS = ['Lindenweg', 'Hauptstraße', 'Kirchgasse', 'Schulstraße', 'Rosenweg', 'Gartenstraße', 'Bergstraße', 'Uferweg', 'Am Markt', 'Birkenallee', 'Mühlenweg', 'Eichenweg', 'Wiesenpfad', 'Tulpenstraße', 'Sonnenhang', 'Akazienweg'];
const PLACE = { latitude: PIECE.ring[0][1] + 0.000123, longitude: PIECE.ring[0][0] + 0.000456 };
let n = 0;
const command = (body) => ({ cid: `meldung-${Date.now().toString(36)}-${n++}`, body });
const made = await call('POST', '/v6/organisations', { key: process.env.SETUP_KEY, body: { name: SECRET.org, owner: { handle: SECRET.handle, display_name: SECRET.leitung, password: SECRET.password } } });
const owner = made.cookie;
const org = made.json.organisation.id;
const aktion = (await call('POST', '/v6/aktionen', { cookie: owner, body: { org_id: org, name: SECRET.aktion } })).json.aktion.id;
ok([200, 201].includes((await call('PUT', `/v7/pieces/${PIECE.name}`, { cookie: owner, raw: readFileSync(process.env.PIECE_FILE) })).status), 'its map');
const pushed = await call('POST', `/v6/aktionen/${aktion}/push`, { cookie: owner, body: { commands: [
  command({ t: 'gruppe', gruppe: { id: 'moos', name: SECRET.gruppe, color: 0, base_rev: 0 } }),
  command({ t: 'gebiet', gebiet: { id: 'distel', art: 'austeilen', gruppe: 'moos', name: SECRET.gebiet, ring: PIECE.ring, base_rev: 0 } }),
  command({ t: 'map-pin', gebiet: 'distel', base_rev: 1, map: { pins: [{ cell: PIECE.cell, name: PIECE.name }], engine: 'e2e', houses: 0 } }),
] } });
ok(pushed.json.answers.every((a) => a.verdict.t === 'accepted'), 'the Aktion is furnished');
const { code } = (await call('POST', '/v6/invites', { cookie: owner, body: { role: 'member', scope: { kind: 'gruppe', org, aktion, gruppe: 'moos' } } })).json;

const browser = await chromium.launch();
const faults = [];
async function device(width, height, more = {}) {
  const context = await browser.newContext({ viewport: { width, height }, ...more });
  await context.route('https://tiles.openfreemap.org/**', (r) => r.abort());
  const page = await context.newPage();
  page.on('console', (m) => { if (/panicked|Content Security Policy/.test(m.text())) faults.push(m.text()); });
  // (with the diagnose mode on, more is recorded: the harder case)
  await page.goto(`${pageBase}/?debug&diag=1`);
  await page.waitForSelector('#splash', { state: 'detached' });
  return { context, page };
}
// a view as the design manifest wants it: in every width it is made for, light and dark
async function view(page, name) {
  const { width, height } = page.viewportSize();
  for (const w of width < 600 ? [360, 390] : [1280, 1440]) {
    for (const colorScheme of ['light', 'dark']) {
      await page.setViewportSize({ width: w, height });
      await page.emulateMedia({ colorScheme });
      await page.waitForTimeout(700);
      is(await page.evaluate(audit, '.sheet.open'), [], `${name} at ${w} px, ${colorScheme}`);
      if (SHOTS) await page.screenshot({ path: `${SHOTS}/meldung-${name}-${w}-${colorScheme}.png` });
    }
  }
  await page.setViewportSize({ width, height });
  await page.emulateMedia({ colorScheme: 'light' });
}
const sheet = (page) => page.locator('.sheet.open');
async function settings(page) {
  const close = sheet(page).getByRole('button', { name: 'Schließen' });
  if (await close.count()) await close.click();
  await page.getByRole('button', { name: 'Konto und Einstellungen' }).click();
}
const report = async (page) => { await settings(page); await sheet(page).getByText('Problem melden').click(); };
const reports = async () => (await call('GET', `/v6/meldungen?aktion=${aktion}`, { cookie: owner })).json.meldungen;
const said = (page, text) => page.getByText(text, { exact: false }).first().waitFor({ timeout: 10000 });

// 2. somebody joins with the code, works, searches, is located, and things go wrong with all those words in them
const phone = await device(360, 740, { geolocation: PLACE, permissions: ['geolocation'] });
const p = phone.page;
await p.evaluate((c) => { location.hash = `code=${c}`; }, code);
await p.reload();
await p.waitForSelector('#splash', { state: 'detached' });
const joining = p.locator('.start-card', { hasText: 'Code' }).first();
await joining.getByLabel('Name').first().fill(SECRET.person);
await joining.locator('.btn.filled').click();
await p.locator('.start .list-item', { hasText: SECRET.aktion }).click();
await p.getByRole('searchbox', { name: 'Suchen oder Befehl' }).waitFor();
if (await sheet(p).count()) await sheet(p).getByRole('button', { name: 'Schließen' }).click();
await p.getByRole('searchbox', { name: 'Suchen oder Befehl' }).click();
await p.getByRole('button', { name: 'Gebiete', exact: true }).click();
await p.locator('.page .list-item', { hasText: SECRET.gebiet }).click();
await p.getByText('Hier verteilen').click();
await p.waitForFunction(() => window.__fmMap?.querySourceFeatures('fm-houses').length > 20, null, { timeout: 15000 });
const house = await p.evaluate(() => {
  const m = window.__fmMap;
  const f = m.querySourceFeatures('fm-houses')[0];
  const [a, , c] = f.geometry.coordinates[0];
  m.jumpTo({ center: [(a[0] + c[0]) / 2, (a[1] + c[1]) / 2], zoom: 17.5 });
  return f.properties.key;
});
await p.waitForTimeout(600);
await p.mouse.click(180, 370);
await p.waitForFunction((k) => window.__fmMap.getFeatureState({ source: 'fm-houses', id: k }).s === 1, house);
await p.getByRole('button', { name: 'Fertig' }).click();
await p.locator('.bench').waitFor({ state: 'detached' });
await p.getByRole('button', { name: 'Mein Standort' }).click();
await p.waitForTimeout(500);
await p.getByRole('searchbox', { name: 'Suchen oder Befehl' }).fill(SECRET.suche);
await p.waitForTimeout(300);
await p.keyboard.press('Escape');
await p.evaluate(async ([s, place, address]) => {
  const words = `${s.fehler}: ${s.person}, ${s.suche}, Kirchgasse 7 (${place.latitude}, ${place.longitude}) ${address} token=${s.password}`;
  setTimeout(() => { throw new Error(words); });
  Promise.reject(new TypeError(words));
  await fetch(`/v6/aktionen/${encodeURIComponent(s.gebiet)}/snapshot?name=${encodeURIComponent(s.person)}`).catch(() => {});
}, [SECRET, PLACE, `${pageBase}/#code=${code}`]);
await p.locator('.maplibregl-map').first().waitFor();

// 3. the report: one sentence, the log can be read before
await report(p);
const form = sheet(p);
ok(await form.getByRole('button', { name: 'Senden' }).isDisabled(), 'nothing is sent without a word');
await form.locator('textarea').fill(`${SECRET.text} öffnet sich nicht`);
is(await form.getByRole('switch', { name: 'Technische Logs gehen mit' }).getAttribute('aria-checked'), 'true', 'the log goes along, and the page says so');
await view(p, 'melden');
await form.getByText('Logs ansehen').click();
await sheet(p).locator('.diag-line').first().waitFor();
await view(p, 'log');
const read = await sheet(p).textContent();
await sheet(p).getByRole('button', { name: 'Zurück', exact: true }).click();
is(await form.locator('textarea').inputValue(), `${SECRET.text} öffnet sich nicht`, 'and back at what was written');
await form.getByRole('button', { name: 'Senden' }).click();
await said(p, 'Meldung gesendet');
const [first] = await until('the report', async () => { const l = await reports(); return l.length === 1 && l; });
is([first.art, first.text], ['fehler', `${SECRET.text} öffnet sich nicht`], 'who manages the Aktion has it');
ok(/Chrome \d+, Linux · 360×740/.test(first.geraet) && first.version, `with device and version (${first.geraet}, ${first.version})`);

// 4. none of all that is in the log
const logOf = async (id) => (await call('GET', `/v6/meldungen/${id}`, { cookie: owner })).json.log;
const cookies = (await phone.context.cookies()).map((c) => c.value);
const me = await p.evaluate(async () => (await (await fetch('/v6/me')).json()).person.id);
const near = (v) => String(v).slice(0, String(v).indexOf('.') + 4);
const words = [
  ...Object.values(SECRET).flatMap((s) => [s, ...s.split(/[ -]/).filter((w) => w.length > 5)]),
  code, code.replaceAll('-', ''), org, aktion, me, ...cookies, ...STREETS, house, near(PLACE.latitude), near(PLACE.longitude), 'distel', PIECE.name,
];
function clean(log, which) {
  const low = log.toLowerCase();
  is(words.filter((w) => w && low.includes(String(w).toLowerCase())), [], `${which}: no name, place, code, id or secret`);
}
const log = await logOf(first.id);
const parsed = JSON.parse(log);
ok(parsed.events.some((e) => e.area === 'error') && parsed.events.length > 5 && parsed.breadcrumbs.length > 0, `the log does hold the faults and the steps (${parsed.events.length}, ${parsed.breadcrumbs.length})`);
clean(log, 'the log sent');
clean(read, 'the log as it was shown');
ok(!/leitung/i.test(JSON.stringify(first)) && !JSON.stringify(first).includes(me), 'and the report does not say who wrote it');

// 5. an idea has no log, and a problem has none when it is left out
await report(p);
await form.getByRole('radio', { name: 'Idee' }).click();
is(await form.getByRole('switch').count(), 0, 'an idea has nothing to leave out');
await form.locator('textarea').fill('Größere Schrift');
await form.getByRole('button', { name: 'Senden' }).click();
await until('the idea', async () => (await reports()).length === 2);
const idea = (await reports()).find((m) => m.art === 'idee');
ok((await logOf(idea.id)) === null, 'an idea comes without a log');
await report(p);
await form.locator('textarea').fill('Ohne Logs');
await form.getByRole('switch', { name: 'Technische Logs gehen mit' }).click();
await form.getByRole('button', { name: 'Senden' }).click();
const bare = await until('the one without', async () => (await reports()).find((m) => m.text === 'Ohne Logs'));
ok((await logOf(bare.id)) === null, 'left out is left out');

// 6. without the network it waits on the device, also over a restart, and arrives once
const waiting = () => p.evaluate(() => new Promise((res) => {
  indexedDB.open('fm7').onsuccess = (e) => {
    const r = e.target.result.transaction('kept').objectStore('kept').getAllKeys(IDBKeyRange.bound('meldung/', 'meldung0'));
    r.onsuccess = () => { e.target.result.close(); res(r.result.length); };
  };
}));
await p.evaluate(() => navigator.serviceWorker.ready);
await phone.context.setOffline(true);
await report(p);
await form.locator('textarea').fill('Im Funkloch');
await form.getByRole('button', { name: 'Senden' }).click();
await said(p, 'Die Meldung geht raus, sobald es wieder geht');
is([await waiting(), (await reports()).length], [1, 3], 'without the network it waits on the device');
await p.reload();
await p.getByRole('button', { name: /Weiter in/ }).click({ timeout: 20000 });
await p.getByRole('searchbox', { name: 'Suchen oder Befehl' }).waitFor();
is(await waiting(), 1, 'also after a restart');
await phone.context.setOffline(false);
const late = await until('what waited', async () => (await reports()).find((m) => m.text === 'Im Funkloch'), 60000);
await until('the device to let go of it', async () => (await waiting()) === 0);
is((await reports()).filter((m) => m.text === 'Im Funkloch').length, 1, 'with the network it goes, once');
const second = await logOf(late.id);
clean(second, 'the log of the second report');
ok(JSON.parse(second).events.some((e) => e.code === 'page.offline'), 'its log tells of the network');

// 7. five a day: the next one waits, and signing out asks before it is lost
for (const text of ['Nummer fünf', 'Nummer sechs']) {
  await report(p);
  await form.locator('textarea').fill(text);
  await form.getByRole('button', { name: 'Senden' }).click();
  await form.locator('textarea').waitFor({ state: 'detached' });
}
is([(await reports()).length, await waiting()], [5, 1], 'the sixth of a day stays on the device');
await settings(p);
await p.getByText('Andere Aktion wählen').click();
await p.getByRole('button', { name: 'Abmelden', exact: true }).click();
await p.locator('.dialog.open').getByText('Eine Meldung ist noch nicht beim Server.').waitFor();
await p.locator('.dialog.open').getByRole('button', { name: 'Trotzdem abmelden' }).click();
await p.getByLabel('Passwort').waitFor();
is(await waiting(), 0, 'signed out: nothing of it is left on the device');

// 8. who manages reads: a list, one of it, its log, and ticks it off
for (const [width, height, wide] of [[360, 740, false], [1440, 900, true]]) {
  const lead = await device(width, height);
  const l = lead.page;
  await l.getByLabel('Name').first().fill(SECRET.handle);
  await l.getByLabel('Passwort').fill(SECRET.password);
  await l.locator('.start-card .btn.filled').first().click();
  await l.locator('.start .list-item', { hasText: SECRET.aktion }).click();
  await l.getByRole('button', { name: 'Konto und Einstellungen' }).waitFor();
  await settings(l);
  await sheet(l).getByText('Meldungen', { exact: true }).click();
  const s = sheet(l);
  await s.locator('.list-item').nth(4).waitFor();
  await view(l, 'liste');
  const box = await s.boundingBox();
  await s.locator('.list-item', { hasText: SECRET.text }).click();
  await s.locator('.meldung-text').waitFor();
  is(await s.locator('.meldungen-list').count(), wide ? 1 : 0, wide ? 'wide: the list stays beside it' : 'a phone: a page of its own');
  ok(!wide || box.width > 700, `the column has room for both (${Math.round(box.width)} px)`);
  ok(await s.getByText('Aufgefallen').isVisible(), 'what the log noticed stands on the page');
  await view(l, 'eine');
  await s.getByText('Alle Logs').click();
  await s.locator('.diag-line').first().waitFor();
  await view(l, 'logs');
  await s.getByRole('button', { name: wide ? 'Zurück zur Meldung' : 'Zurück', exact: true }).click();
  // the first one ticks it off, the second one opens it again
  await s.getByRole('button', { name: wide ? 'Wieder öffnen' : 'Erledigt', exact: true }).click();
  await s.getByRole('button', { name: wide ? 'Erledigt' : 'Wieder öffnen', exact: true }).waitFor();
  is((await reports()).filter((m) => m.done_at).length, wide ? 0 : 1, wide ? 'opened again' : 'ticked off');
  if (!wide) await s.getByRole('button', { name: 'Zurück', exact: true }).click();
  await s.getByRole('heading', { name: 'Erledigt' }).waitFor({ state: wide ? 'detached' : 'visible' });
  checks++;
  await lead.context.close();
}
// 9. English has to fit into the same places (manifest §4.6)
const en = await device(360, 740);
await en.page.goto(`${pageBase}/?debug&sprache=en`);
await en.page.getByLabel('Name').first().fill(SECRET.handle);
await en.page.getByLabel('Passwort').fill(SECRET.password);
await en.page.locator('.start-card .btn.filled').first().click();
await en.page.locator('.start .list-item', { hasText: SECRET.aktion }).click();
for (const [entry, there] of [['Report a problem', 'Technical logs are included'], ['Reports', 'Open']]) {
  await en.page.locator('.searchbar .btn, .searchbar button').last().click();
  await sheet(en.page).getByText(entry, { exact: true }).click();
  await sheet(en.page).getByText(there, { exact: true }).waitFor();
  await view(en.page, `en-${entry.split(' ')[0]}`);
  await sheet(en.page).locator('.sheet-head .btn').last().click();
}
is(faults, [], 'no faults in the pages');
await browser.close();
console.log(`meldung flow: ${checks} checks passed`);
