// Reporting a problem, against the real server on workerd (run by scripts/fm-edge-local.sh): somebody whose app is full of names, places and
// secrets reports, also without the network; who manages the Aktion reads it, and none of all that is in the log that came along.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { audit } from './audit.mjs';
import { readField } from './field.mjs';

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
// (not a round one: a browser measures in tenths of a millisecond, so "51.200000000186" is also a timing, "51.201" is only the place)
const PLACE = { latitude: PIECE.ring[0][1] + 0.001239, longitude: PIECE.ring[0][0] + 0.001456 };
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
  await context.addInitScript(readField);
  const page = await context.newPage();
  page.on('console', (m) => { if (/panicked|Content Security Policy/.test(m.text()) && !m.text().includes('asked to fail')) faults.push(m.text()); });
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
      is(await page.evaluate(audit, '.sheet.open, .shell ~ .page'), [], `${name} at ${w} px, ${colorScheme}`);
      if (SHOTS) await page.screenshot({ path: `${SHOTS}/meldung-${name}-${w}-${colorScheme}.png` });
    }
  }
  await page.setViewportSize({ width, height });
  await page.emulateMedia({ colorScheme: 'light' });
}
// what is open: a page on a phone, a sheet at the side of a wide screen
const sheet = (page) => page.locator('.sheet.open, .shell ~ .page');
// to the map: the sheet closes, from a page it is the way back, step by step
async function away(page) {
  const close = sheet(page).getByRole('button', { name: 'Schließen' });
  if (await close.count()) await close.click();
  for (let steps = 0; await sheet(page).count(); steps++) {
    assert.ok(steps < 6, 'the way back ends on the map');
    await sheet(page).getByRole('button', { name: 'Zurück', exact: true }).click();
    await page.waitForTimeout(50);
  }
}
/** To a place by its tile, out of the menu at the bottom left of a phone. */
const tile = async (page, name) => { await page.getByRole('button', { name: 'Menü', exact: true }).click(); await page.locator('.menu-tiles.open .tile', { hasText: name }).click(); };
// what a phone has in its menu, a desktop has behind the picture of the person
const ownPlace = (page) => page.getByRole('button', { name: /^(Menü|Konto und Einstellungen)$/ });
async function settings(page) {
  await away(page);
  if (await page.locator('.shell.phone').count()) await tile(page, 'Einstellungen');
  else await ownPlace(page).click();
}
const report = async (page) => { await settings(page); await sheet(page).getByText('Problem melden').click(); };
const reports = async () => (await call('GET', `/v6/meldungen?aktion=${aktion}`, { cookie: owner })).json.meldungen;
const said = (page, text) => page.getByText(text, { exact: false }).first().waitFor({ timeout: 10000 });

// 2. somebody joins with the code, works, searches, is located, and things go wrong with all those words in them
const phone = await device(360, 740, { geolocation: PLACE, permissions: ['geolocation'] });
const p = phone.page;
// (twice, with a page in between: the log is to tell of more than one page)
const follow = () => p.evaluate((c) => { location.hash = `code=${c}`; }, code);
await follow();
await p.reload();
await p.waitForSelector('#splash', { state: 'detached' });
await follow();
await p.getByLabel('Dein Name').fill(SECRET.person);
await p.locator('.start-card .btn.filled', { hasText: 'Beitreten' }).click();
await p.getByRole('searchbox', { name: 'Suchen oder Befehl' }).waitFor();
await away(p);
await tile(p, 'Gebiete');
await p.locator('.page .list-item', { hasText: SECRET.gebiet }).click();
await p.getByText('Hier verteilen').click();
await p.waitForFunction(() => window.__field.all('houses').length > 20, null, { timeout: 15000 });
const house = await p.evaluate(() => {
  const m = window.__fmMap;
  const f = window.__field.all('houses')[0];
  const [a, , c] = f.geometry.coordinates[0];
  m.jumpTo({ center: [(a[0] + c[0]) / 2, (a[1] + c[1]) / 2], zoom: 17.5 });
  return f.key;
});
await p.waitForTimeout(600);
await p.mouse.click(180, 370);
await p.waitForFunction((k) => window.__field.state('houses', k).s === 1, house);
// (on the map a house is a number; its id is what the server keeps the mark under)
const mark = await until('the mark', async () => (await call('GET', `/v6/aktionen/${aktion}/marks?gebiet=distel`, { cookie: owner })).json.tail.at(-1));
const houseId = mark.event.key.replace('h:', '');
ok(houseId.length > 5, `the id of the house (${houseId})`);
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
const logs = form.getByRole('switch', { name: /^Technische Logs mitsenden/ });
is(await logs.getAttribute('aria-checked'), 'false', 'a member chooses whether the log goes along');
await form.getByText('Was gesendet wird').click();
await sheet(p).getByRole('heading', { name: 'Gerät' }).waitFor();
is(await sheet(p).locator('.diag-line').count(), 0, 'not chosen, there is none in what is sent');
ok(/Chrome \d+, Linux/.test(await sheet(p).textContent()), 'but what else goes is said');
await view(p, 'ohne-log');
await sheet(p).getByRole('button', { name: 'Zurück', exact: true }).click();
await logs.click();
await view(p, 'melden');
await form.getByText('Was gesendet wird').click();
await sheet(p).locator('.diag-line').first().waitFor();
ok(await sheet(p).getByText('Zeitraum').isVisible(), 'and from when to when it tells');
await view(p, 'log');
const read = await sheet(p).locator('.meldung-log').textContent();
// what is read and then sent stays as it was read, whatever happens after
const fault = (page, kind) => page.evaluate((k) => { setTimeout(() => { throw new window[k]('one more'); }); return new Promise((r) => setTimeout(r, 50)); }, kind);
await fault(p, 'RangeError');
await sheet(p).getByRole('button', { name: 'Zurück', exact: true }).click();
is(await form.locator('textarea').inputValue(), `${SECRET.text} öffnet sich nicht`, 'and back at what was written');
// a slow way: the page is free at once, a second tap finds nothing to send, and the next one can be written meanwhile
let arrive;
const slow = new Promise((r) => { arrive = r; });
let posts = 0;
await p.route('**/v6/meldungen', async (route) => { posts++; await slow; await route.continue(); });
await form.getByRole('button', { name: 'Senden' }).evaluate((b) => { b.click(); b.click(); });
await form.locator('textarea').waitFor({ state: 'detached' });
await report(p);
is(await form.locator('textarea').inputValue(), '', 'what is on its way is not there to be sent again');
await form.locator('textarea').fill('Schon das Nächste');
arrive();
await said(p, 'Meldung gesendet');
is([posts, await form.locator('textarea').inputValue()], [1, 'Schon das Nächste'], 'sent once, and what was written meanwhile stays');
await p.unroute('**/v6/meldungen');
await form.locator('textarea').fill('');
const [first] = await until('the report', async () => { const l = await reports(); return l.length === 1 && l; });
is([first.art, first.text], ['fehler', `${SECRET.text} öffnet sich nicht`], 'who manages the Aktion has it');
ok(/Chrome \d+, Linux · 360×740/.test(first.geraet) && first.version, `with device and version (${first.geraet}, ${first.version})`);

// 4. none of all that is in the log
const logOf = async (id) => (await call('GET', `/v6/meldungen/${id}`, { cookie: owner })).json.log;
const cookies = (await phone.context.cookies()).map((c) => c.value);
const me = await p.evaluate(async () => (await (await fetch('/v6/me')).json()).person.id);
ok([PLACE.latitude, PLACE.longitude].every((v) => !near(v).endsWith('00')), 'the place can be told from a timing');
function near(v) { return String(v).slice(0, String(v).indexOf('.') + 4); }
const words = [
  ...Object.values(SECRET).flatMap((s) => [s, ...s.split(/[ -]/).filter((w) => w.length > 5)]),
  code, code.replaceAll('-', ''), org, aktion, me, ...cookies, ...STREETS, houseId, near(PLACE.latitude), near(PLACE.longitude), 'distel', PIECE.name,
];
function clean(log, which) {
  const low = log.toLowerCase();
  is(words.filter((w) => w && low.includes(String(w).toLowerCase())), [], `${which}: no name, place, code, id or secret`);
}
const log = await logOf(first.id);
const parsed = JSON.parse(log);
ok(!parsed.events.some((e) => e.message.startsWith('RangeError')), 'and it is the log that was read');
ok(parsed.events.some((e) => e.area === 'error') && parsed.events.length > 5 && parsed.breadcrumbs.length > 0, `the log does hold the faults and the steps (${parsed.events.length}, ${parsed.breadcrumbs.length})`);
clean(log, 'the log sent');
clean(read, 'the log as it was shown');
ok(!/leitung/i.test(JSON.stringify(first)) && !JSON.stringify(first).includes(me), 'and the report does not say who wrote it');

// 5. an idea has no log, and a problem has none when it is left out
// (the page was open all the time: opened anew, the log is a new one, as section 6 sees)
// what the server refuses comes back, with a way to it, and is not lost
await p.route('**/v6/meldungen', (route) => route.fulfill({ status: 400, json: {} }));
await report(p);
await form.locator('textarea').fill('Größere Schrift');
await form.getByRole('radio', { name: 'Idee' }).click();
await form.getByRole('button', { name: 'Senden' }).click();
await p.locator('.snackbar.open').getByRole('button', { name: 'Zur Meldung' }).click();
await p.unroute('**/v6/meldungen');
is([await form.locator('textarea').inputValue(), await form.getByRole('radio', { name: 'Idee' }).getAttribute('aria-checked')], ['Größere Schrift', 'true'], 'refused: it is there again');
await form.locator('textarea').fill('x'.repeat(950));
await form.getByText('950 von 1000 Zeichen').waitFor();
await view(p, 'lang');
is(await form.getByRole('switch').count(), 0, 'an idea has nothing to leave out');
await form.locator('textarea').fill('Größere Schrift');
await form.getByRole('button', { name: 'Senden' }).click();
await until('the idea', async () => (await reports()).length === 2);
const idea = (await reports()).find((m) => m.art === 'idee');
ok((await logOf(idea.id)) === null, 'an idea comes without a log');
await report(p);
await form.locator('textarea').fill('Ohne Logs');
is(await logs.getAttribute('aria-checked'), 'false', 'chosen once is not chosen for the next one');
await form.getByRole('button', { name: 'Senden' }).click();
// where it hurts, asked first and reached from the menu and from the search; it is enough without a word, and one about syncing is serious
await away(p);
await p.getByRole('button', { name: 'Menü', exact: true }).click();
await p.waitForTimeout(400);
await view(p, 'menue');
await p.locator('.menu-tiles.open .tile', { hasText: 'Melden' }).click();
await form.getByText('Idee statt Fehler').waitFor();
await away(p);
// an idea has a way of its own: from the menu, the search and the settings, each right to its words
const find = p.getByRole('searchbox', { name: 'Suchen oder Befehl' });
const byTile = () => tile(p, 'Idee');
const bySearch = async () => { await find.fill('vorschlag'); await p.locator('.hits').getByText('Idee einreichen').click(); };
const bySettings = async () => { await settings(p); await form.getByText('Idee einreichen').click(); };
for (const [way, go] of Object.entries({ byTile, bySearch, bySettings })) {
  await go();
  await form.locator('textarea').waitFor();
  is(await form.getByRole('radio', { name: 'Idee' }).getAttribute('aria-checked'), 'true', `an idea, ${way}`);
  await away(p);
}
// (what is written stays, and is what was tapped last)
await byTile();
await form.locator('textarea').fill('Dunkle Karte');
await report(p);
is([await form.getByRole('radio', { name: 'Fehler' }).getAttribute('aria-checked'), await form.locator('textarea').inputValue()], ['true', 'Dunkle Karte'], 'a fault was asked for');
await form.locator('textarea').fill('');
await away(p);
await find.fill('feedback');
await p.locator('.hits').getByText('Problem melden').click();
await form.getByText('Idee statt Fehler').waitFor();
await view(p, 'wo');
await form.getByText('Etwas anderes').click();
await form.locator('textarea').waitFor();
await form.getByText('Etwas anderes').click();
is(await form.locator('.list-item[aria-current]').count(), 1, 'the one chosen is marked');
await form.getByText('Abgleich mit anderen').click();
await form.locator('textarea').waitFor();
// a picture goes along when it is picked, made small, looked at before, and without what a photo says about itself
const pick = async (name, buffer, mimeType = 'image/jpeg') => {
  const chooser = p.waitForEvent('filechooser');
  await form.locator('.list-item', { hasText: 'Screenshot' }).click();
  await (await chooser).setFiles({ name, mimeType, buffer });
};
await pick('kaputt.jpg', Buffer.from('kein Bild'));
await said(p, 'Dieses Bild lässt sich nicht öffnen.');
is(await form.locator('.meldung-bild').count(), 0, 'what cannot be opened is not taken');
await p.locator('.snackbar.open').getByRole('button', { name: 'Schließen' }).click();
// noise is the hardest to make small; and the comment stands where a photo keeps its place
const photo = await p.evaluate(() => {
  const c = Object.assign(document.createElement('canvas'), { width: 1440, height: 3120 }); const pen = c.getContext('2d'); const d = pen.createImageData(1440, 3120);
  for (let i = 0; i < d.data.length; i += 4) { d.data[i] = i / 1440 % 256; d.data[i + 1] = Math.random() * 256; d.data[i + 2] = Math.random() * 256; d.data[i + 3] = 255; }
  pen.putImageData(d, 0, 0); return c.toDataURL('image/jpeg', 0.9).split(',')[1];
});
const bytes = Buffer.from(photo, 'base64'); const hidden = Buffer.from('Aufgenommen in 51.2005');
const comment = Buffer.concat([Buffer.from([0xff, 0xfe, 0, hidden.length + 2]), hidden]);
await pick('foto.jpg', Buffer.concat([bytes.subarray(0, 2), comment, bytes.subarray(2)]));
await form.locator('.meldung-bild img').waitFor();
await form.getByText('Stehen Namen darauf?').waitFor();
await view(p, 'bild');
await form.getByRole('button', { name: 'Screenshot entfernen' }).click();
await form.locator('.meldung-bild').waitFor({ state: 'detached' });
await pick('foto.jpg', Buffer.concat([bytes.subarray(0, 2), comment, bytes.subarray(2)]));
await form.locator('.meldung-bild img').waitFor();
await form.getByText('Was gesendet wird').click();
await form.getByRole('heading', { name: 'Gerät' }).waitFor();
const before = await form.locator('.meldung-bild img').getAttribute('src');
await form.getByRole('button', { name: 'Zurück', exact: true }).click();
ok(await form.getByRole('button', { name: 'Senden' }).isEnabled(), 'without a word it can be sent');
await form.getByRole('radio', { name: 'Idee' }).click();
ok(await form.getByRole('button', { name: 'Senden' }).isDisabled(), 'an idea needs one');
await form.getByRole('radio', { name: 'Fehler' }).click();
await view(p, 'mit-bereich');
await form.getByRole('button', { name: 'Senden' }).click();
const sync = await until('the one about syncing', async () => (await reports()).find((m) => m.bereich === 'abgleich'));
is([sync.text, sync.schwer, (await reports())[0].id], ['', true, sync.id], 'and it is the first of the list');
const { bild } = (await call('GET', `/v6/meldungen/${sync.id}`, { cookie: owner })).json;
ok(before === `data:image/jpeg;base64,${bild}`, 'the picture that was shown is the one that came');
ok(bild.length <= 300000 && !Buffer.from(bild, 'base64').includes(hidden), `made small (${bild.length} characters), and nothing goes along but what can be seen`);
const bare = await until('the one without', async () => (await reports()).find((m) => m.text === 'Ohne Logs'));
ok((await logOf(bare.id)) === null, 'not chosen, it does not go');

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
await logs.click();
await form.getByText('Was gesendet wird').click();
await sheet(p).locator('.diag-line').first().waitFor();
await away(p);
await fault(p, 'SyntaxError');
await report(p);
await form.locator('textarea').fill('Im Funkloch');
await logs.click();
await form.getByRole('button', { name: 'Senden' }).click();
await said(p, 'Wird gesendet, sobald du Netz hast');
is([await waiting(), (await reports()).length], [1, 4], 'without the network it waits on the device');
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
ok(JSON.parse(second).events.some((e) => e.message.startsWith('SyntaxError')), 'and of a fault that came after a log was read and left');

// 7. five a day: the next one waits, and signing out asks before it is lost
// (the page closes at once, the log is gathered after that: each has to be where it belongs before the next one)
for (const [text, there] of [
  ['Nummer sechs', () => said(p, 'Für heute sind es genug')],
]) {
  await report(p);
  await form.locator('textarea').fill(text);
  await form.getByRole('button', { name: 'Senden' }).click();
  await there();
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
// more than fits on the screen, so many that there is a second page: from other people and other days, so straight into what the server answers
const now = Date.now();
const many = (n) => ({ id: `x${n}`, aktion_id: aktion, at: now - 9e6 - n * 6e6, written_at: now - 9e6 - n * 6e6, art: 'idee', text: { 7: 'Quittengelee', 8: 'Stachelbeere' }[n] ?? `Wunsch Nummer ${n}`, version: first.version, geraet: first.geraet, done_at: n < 100 ? null : now, bereich: null, schwer: false });
for (const [width, height, wide] of [[360, 740, false], [1440, 900, true]]) {
  const lead = await device(width, height);
  const l = lead.page;
  await l.getByLabel('Name').first().fill(SECRET.handle);
  await l.getByLabel('Passwort').fill(SECRET.password);
  await l.locator('.start-card .btn.filled').first().click();
  await l.locator('.start .list-item', { hasText: SECRET.aktion }).click();
  await ownPlace(l).waitFor();
  if (!wide) {
    // whoever leads has every tile, on a server two more than in the try-out: a small phone, also held sideways, still shows all at once, each with its whole name
    await away(l);
    await ownPlace(l).click();
    await l.locator('.menu-tiles.open .tile', { hasText: 'Melden' }).waitFor();
    is(await l.locator('.menu-tiles .tile').count(), 10, 'all the tiles');
    for (const [w, h] of [[320, 568], [360, 640], [740, 360]]) {
      await l.setViewportSize({ width: w, height: h });
      await l.waitForTimeout(400);
      if (SHOTS) await l.screenshot({ path: `${SHOTS}/meldung-menue-leitung-${w}.png` });
      is(await l.evaluate(() => [...document.querySelectorAll('.menu-tiles, .menu-tiles .tile')].filter((e) => e.scrollHeight > e.clientHeight + 1 || e.scrollWidth > e.clientWidth + 1).map((e) => e.innerText)), [], `the menu fits at ${w}x${h}`);
    }
    await l.keyboard.press('Escape');
    await l.setViewportSize({ width, height });
  }
  const s = sheet(l);
  const back = s.getByRole('button', { name: 'Zurück', exact: true });
  const open = async () => { await settings(l); await s.getByText('Meldungen', { exact: true }).click(); };
  const rows = () => s.locator('.list-heading + .list .list-item');
  const choose = async (text) => { await s.locator('.list-item', { hasText: text }).click(); await s.locator('.meldung-text', { hasText: text }).waitFor(); };
  await open();
  await rows().nth(4).waitFor();
  await view(l, 'liste');
  // (on the wide screen the first one is ticked off already)
  is(await s.locator('.list-heading').allTextContents(), ['Schwere Fehler', 'Offen', ...(wide ? ['Erledigt'] : [])], 'the serious ones first');
  // only some of them: by kind, and by where it hurts
  const shown = async (n) => { await until(`${n} rows`, async () => (await rows().count()) === n); checks++; };
  await s.getByRole('radio', { name: 'Ideen' }).click();
  await shown(1);
  is(await s.getByText('Alle Bereiche').count(), 0, 'an idea hurts nowhere');
  await s.getByRole('radio', { name: 'Fehler' }).click();
  await shown(4);
  await s.getByText('Alle Bereiche').click();
  await s.getByText('Einladen und Beitreten').waitFor();
  await view(l, 'bereiche');
  await s.getByText('Abgleich mit anderen').click();
  await shown(1);
  await view(l, 'gefiltert');
  // who reads it sees the picture, and in its own size when it is tapped
  await rows().first().click();
  const picture = s.locator('.meldung-bild img');
  await picture.waitFor();
  await until('it to be there', () => picture.evaluate((i) => i.complete && i.naturalWidth > 0));
  await view(l, 'eine-bild');
  const small = (await picture.boundingBox()).width;
  await s.getByRole('button', { name: 'Screenshot groß zeigen' }).click();
  ok((await picture.boundingBox()).width > small, 'a tap makes it large');
  await s.getByRole('button', { name: 'Screenshot groß zeigen' }).click();
  if (!wide) await back.click();
  await s.locator('.list-item', { hasText: 'Bereich' }).click();
  await s.getByText('Markieren', { exact: true }).click();
  await s.getByText('Nichts gefunden').waitFor();
  await s.locator('.list-item', { hasText: 'Bereich' }).click();
  await s.getByText('Alle Bereiche').click();
  await shown(4);
  await s.getByRole('radio', { name: 'Alle' }).click();
  await shown(5);
  const box = await s.boundingBox();
  await choose(SECRET.text);
  is(await s.locator('.meldungen-list').count(), wide ? 1 : 0, wide ? 'wide: the list stays beside it' : 'a phone: a page of its own');
  ok(!wide || box.width > 700, `the column has room for both (${Math.round(box.width)} px)`);
  ok(await s.getByText('Aufgefallen').isVisible(), 'what the app noticed stands on the page');
  ok(/unerwartete Fehler/.test(await s.locator('.diag-finding').first().textContent()), 'in a sentence');
  await view(l, 'eine');
  await s.getByText('Technische Logs').click();
  await s.locator('.diag-line').first().waitFor();
  await view(l, 'logs');
  await s.locator('.meldung-werte h3').evaluate((h) => h.scrollIntoView());
  await view(l, 'werte');
  ok(await s.getByText('Fehler und Warnungen').count(), 'its log names the faults by kind');
  await s.getByRole('button', { name: wide ? 'Zurück zur Meldung' : 'Zurück', exact: true }).click();
  // out of reach: it says so, and no longer once the next try has worked
  await l.route(`**/v6/meldungen/${first.id}`, (route) => route.abort());
  const press = () => s.getByRole('button', { name: wide ? 'Wieder öffnen' : 'Erledigt', exact: true }).click();
  await press();
  await l.locator('.snackbar.open', { hasText: 'Der Server antwortet gerade nicht.' }).waitFor();
  await l.unroute(`**/v6/meldungen/${first.id}`);
  // the first one ticks it off, the second one opens it again; the server is slow, and the person goes on before it answers
  let answer;
  const slowly = new Promise((r) => { answer = r; });
  await l.route(`**/v6/meldungen/${first.id}`, async (route) => { if (route.request().method() === 'PATCH') await slowly; await route.continue(); });
  await press();
  await l.locator('.snackbar.open').waitFor({ state: 'detached', timeout: 1000 });
  if (wide) await choose('Größere Schrift');
  else await back.click();
  answer();
  await until('the server to have it', async () => (await reports()).filter((m) => m.done_at).length === (wide ? 0 : 1));
  checks++;
  await s.getByRole('heading', { name: 'Erledigt' }).waitFor({ state: wide ? 'detached' : 'visible' });
  checks++;
  if (wide) ok(await s.locator('.meldung-text', { hasText: 'Größere Schrift' }).isVisible(), 'and what was opened meanwhile stays');
  await l.unroute(`**/v6/meldungen/${first.id}`);

  // a long list: it is where it was after reading one of it
  await l.route('**/v6/meldungen?*', async (route) => {
    const older = route.request().url().includes('before=');
    const more = [...Array(40).keys()].map((n) => many(older ? 100 + n : n));
    await route.fulfill({ json: { meldungen: more, next: older ? null : '0.1.x' } });
  });
  await l.route('**/v6/meldungen/x*', (route) => {
    const n = Number(route.request().url().split('/x').pop());
    return n === 7 ? route.fulfill({ status: 404, json: {} }) : n === 8 ? route.abort() : route.fulfill({ json: { meldung: { ...many(n), text: `Wunsch Nummer ${n}\n${'Mehr dazu. '.repeat(80)}` }, log: null } });
  });
  await open();
  await rows().nth(39).waitFor();
  await view(l, 'lange-liste');
  await s.getByRole('button', { name: 'Ältere laden' }).click();
  await rows().nth(79).waitFor();
  const top = () => l.evaluate((q) => Math.round(document.querySelector(q).scrollTop), wide ? '.meldungen-list' : '.page-scroll');
  await s.locator('.list-item', { hasText: 'Wunsch Nummer 130' }).scrollIntoViewIfNeeded();
  const before = await top();
  const were = await rows().allTextContents();
  is(were.length, 80, `both pages (${were.length})`);
  ok(before > 1000, `far down (${before} px)`);
  await choose('Wunsch Nummer 130');
  const text = await s.locator('.meldung-text').boundingBox();
  ok(text.y > 0 && text.y < 250, `the one chosen begins at its top (${Math.round(text.y)} px)`);
  if (SHOTS) await l.screenshot({ path: `${SHOTS}/meldung-lang-${width}.png` });
  // the text goes by under the actions, and nothing of it is seen or hit beside and below them
  const below = await s.locator('.acts').evaluate((a) => {
    const { left, top, bottom, height } = a.getBoundingClientRect();
    return [[left - 12, top + height / 2], [left + 20, bottom + 6]].map(([x, y]) => Boolean(document.elementFromPoint(x, y)?.closest('.meldung-text')));
  });
  is(below, [false, false], 'no text beside or below the actions');
  if (!wide) { await back.click(); await rows().nth(79).waitFor(); await l.waitForTimeout(100); }
  const after = await rows().allTextContents();
  is([await top(), after.filter((r) => !were.includes(r)), were.filter((r) => !after.includes(r))], [before, [], []], 'back: the list is as it was left');
  await s.getByRole('searchbox').fill('Quittengelee');
  await rows().nth(1).waitFor({ state: 'detached' });
  await rows().first().click();
  await s.getByText('Diese Meldung wurde gelöscht').waitFor();
  await view(l, 'weg');
  await s.getByRole('button', { name: 'Zur Liste' }).click();
  is(await s.getByRole('searchbox').inputValue(), 'Quittengelee', 'what was searched is still there');
  await s.getByText('Nichts gefunden.').waitFor();
  await s.getByRole('searchbox').fill('Stachelbeere');
  await rows().first().click();
  await s.getByText('Der Server ist nicht erreichbar').waitFor();
  await view(l, 'unerreichbar');
  // with a filter fewer are left: what is searched is still seen, and can be cleared
  await l.unroute('**/v6/meldungen?*');
  await l.route('**/v6/meldungen?*', (r) => r.fulfill({ json: { meldungen: [many(1)], next: null } }));
  if (!wide) await back.click();
  await s.getByRole('radio', { name: 'Ideen' }).click();
  await s.getByText('Nichts gefunden.').waitFor();
  await s.getByRole('searchbox').fill('');
  await rows().first().waitFor();
  is(await rows().count(), 1, 'and then it is there');
  // nothing there, and nothing to be had
  for (const [name, says, respond] of [['leer', 'Noch keine Meldungen', (r) => r.fulfill({ json: { meldungen: [], next: null } })], ['ohne-netz', 'Der Server ist nicht erreichbar', (r) => r.abort()]]) {
    await l.unroute('**/v6/meldungen?*');
    await l.route('**/v6/meldungen?*', respond);
    await open();
    await s.getByText(says).waitFor();
    await view(l, name);
  }
  if (wide) await leftWithTheLogOpen(l, s);
  await fromAnError(l, s);
  await lead.context.close();
}
// the Aktion is left while the log is read (beside a sheet the search is there): a fault after that is in the log of the next report
async function leftWithTheLogOpen(l, s) {
  await settings(l);
  await s.getByText('Problem melden').click();
  is(await s.getByRole('switch', { name: /^Technische Logs mitsenden/ }).getAttribute('aria-checked'), 'true', 'for who gets the reports it is on');
  await s.getByText('Was gesendet wird').click();
  await s.locator('.diag-line').first().waitFor();
  await l.getByRole('searchbox', { name: 'Suchen oder Befehl' }).fill('Aktion verlassen');
  await l.getByRole('button', { name: /^Aktion verlassen/ }).first().click();
  await l.locator('.start .list-item', { hasText: SECRET.aktion }).click();
  await ownPlace(l).waitFor();
  await fault(l, 'RangeError');
  await settings(l);
  await s.getByText('Problem melden').click();
  await s.getByText('Was gesendet wird').click();
  await s.locator('.diag-line', { hasText: 'RangeError' }).first().waitFor();
  checks++;
}
// an error message can be reported where it stands, and so can a fault that stopped the app
async function fromAnError(l, s) {
  const { width } = l.viewportSize();
  const field = s.locator('textarea');
  await away(l);
  const bar = l.locator('.snackbar.open');
  const button = bar.getByRole('button', { name: 'Melden', exact: true });
  const locate = async (fails) => {
    if (fails) await l.evaluate(() => { navigator.geolocation.watchPosition = (_, failed) => { setTimeout(() => failed({ code: 2 })); return 1; }; });
    await l.getByRole('button', { name: 'Mein Standort' }).click();
    await bar.waitFor();
    await l.waitForTimeout(400);
    return (await bar.locator('.grow').textContent()).trim();
  };
  await locate(false);
  is(await button.count(), 0, 'what the person themselves has to allow is no fault to report');
  const words = await locate(true);
  if (SHOTS) await l.screenshot({ path: `${SHOTS}/meldung-fehlermeldung-${width}.png` });
  await bar.getByRole('button', { name: 'Schließen' }).click();
  await l.waitForFunction(() => !document.activeElement.closest('.snackbar'));
  ok(await l.locator('.snackbar').evaluate((b) => [...b.querySelectorAll('button')].every((x) => { x.focus(); return document.activeElement !== x; })), 'closed, none of its buttons can be reached');
  await locate(true);
  await button.click();
  ok(words.length > 10 && (await field.inputValue()).trim() === words, `the report begins with what the message said (${words})`);
  await away(l);
  await settings(l);
  await s.getByText('Problem melden').click();
  is(await field.inputValue(), '', 'left as it was, nothing of it stays');
  // sent and refused, it is what the person wanted to say
  await away(l);
  await locate(true);
  await button.click();
  await l.unroute('**/v6/meldungen');
  await l.route('**/v6/meldungen', (r) => r.fulfill({ status: 400, json: {} }));
  await s.getByRole('button', { name: 'Senden' }).click();
  for (const again of [1, 2]) {
    if (again === 1) await bar.getByRole('button', { name: 'Zur Meldung' }).click();
    else { await settings(l); await s.getByText('Problem melden').click(); }
    is((await field.inputValue()).trim(), words, `refused: it is there again (${again})`);
  }
  await field.fill('');
  await away(l);
  await l.evaluate(() => { try { window.__fmFail(); } catch { /* the fault itself */ } });
  await l.locator('#crash').waitFor();
  is(await l.evaluate(audit, '#crash'), [], 'the card of a fault');
  if (SHOTS) await l.screenshot({ path: `${SHOTS}/meldung-absturz-${width}.png` });
  await l.locator('#crash').getByRole('link', { name: 'Melden', exact: true }).click();
  await l.locator('.start .list-item', { hasText: SECRET.aktion }).click();
  await field.waitFor();
  is([...new URL(l.url()).searchParams.keys()], ['debug', 'diag'], 'the address is as it was: the next start opens nothing');
  // (`diag=1` opened the diagnosis before it: that is the step between it and the map)
  for (const [step, open] of [[1, 1], [0, 0]]) {
    await l.goBack({ waitUntil: 'commit' }).catch(() => {});
    await l.waitForFunction((n) => history.state === n, step, { timeout: 3000 });
    await field.waitFor({ state: 'detached', timeout: 2000 });
    await l.waitForTimeout(400);
    is([await l.locator('.shell').count(), await l.locator(':is(.sheet.open, .page)').count()], [1, open], `the way back from it is one step at a time, the app is still there (${step})`);
  }
  await report(l);
  await s.getByText('Was gesendet wird').click();
  await s.locator('.diag-line.error').first().waitFor();
  checks++;
}
// 9. English has to fit into the same places (manifest §4.6)
const en = await device(360, 740);
await en.page.goto(`${pageBase}/?debug&sprache=en`);
await en.page.getByLabel('Name').first().fill(SECRET.handle);
await en.page.getByLabel('Passwort').fill(SECRET.password);
await en.page.locator('.start-card .btn.filled').first().click();
await en.page.locator('.start .list-item', { hasText: SECRET.aktion }).click();
for (const [entry, there] of [['Report a problem', 'Send technical logs'], ['Reports', 'Open']]) {
  for (let back = sheet(en.page).getByRole('button', { name: 'Back', exact: true }); await back.count();) await back.click();
  await en.page.getByRole('button', { name: 'Menu', exact: true }).click();
  await en.page.locator('.menu-tiles.open .tile', { hasText: 'Settings' }).click();
  await sheet(en.page).getByText(entry, { exact: true }).click();
  await sheet(en.page).getByText(there, { exact: true }).waitFor();
  await view(en.page, `en-${entry.split(' ')[0]}`);
}
is(faults, [], 'no faults in the pages');
await browser.close();
console.log(`meldung flow: ${checks} checks passed`);
