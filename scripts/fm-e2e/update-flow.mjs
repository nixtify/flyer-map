// An installed app moves to a newer build while it is used (run by scripts/fm-edge-local.sh, against the server on workerd): a build that does
// not arrive whole changes nothing, one that comes while somebody marks is only offered, the marks not sent yet survive the change, and with
// nobody at work the app changes by itself and stands in the same Aktion again.
import { readField } from './field.mjs';
import assert from 'node:assert/strict';
import { appendFileSync, readFileSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { join } from 'node:path';
import { twoBuilds } from './two-builds.mjs';

const { chromium } = createRequire(import.meta.url)('playwright');
const { BASE, SETUP_KEY, PIECE_FILE } = process.env;
const PIECE = JSON.parse(process.env.PIECE);
let checks = 0;
const ok = (c, what) => { checks++; assert.ok(c, what); };

async function call(method, path, { body, raw, cookie, key } = {}) {
  const headers = { origin: BASE, ...(cookie ? { cookie } : {}), ...(key ? { 'x-setup-key': key } : {}), ...(body ? { 'content-type': 'application/json' } : {}) };
  const res = await fetch(BASE + path, { method, headers, body: raw ?? (body && JSON.stringify(body)) });
  assert.ok(res.ok, `${method} ${path}: ${res.status}`);
  return { json: await res.json().catch(() => null), cookie: res.headers.get('set-cookie')?.split(';')[0] };
}

// an Aktion with one Gebiet and its map (a name of its own: the check can run again against the same server)
const handle = `uta-${Date.now().toString(36)}`;
const made = await call('POST', '/v6/organisations', { key: SETUP_KEY, body: { name: 'Verein Update', owner: { handle, display_name: 'Uta', password: 'correct horse battery' } } });
const cookie = made.cookie;
const aktion = (await call('POST', '/v6/aktionen', { cookie, body: { org_id: made.json.organisation.id, name: 'Herbst' } })).json.aktion.id;
await call('PUT', `/v7/pieces/${PIECE.name}`, { cookie, raw: readFileSync(PIECE_FILE) });
const bodies = [
  { t: 'gruppe', gruppe: { id: 'nord', name: 'Nord', color: 0, base_rev: 0 } },
  { t: 'gebiet', gebiet: { id: 'nordstadt', art: 'austeilen', gruppe: 'nord', name: 'Nordstadt', ring: PIECE.ring, base_rev: 0 } },
  { t: 'map-pin', gebiet: 'nordstadt', base_rev: 1, map: { pins: [{ cell: PIECE.cell, name: PIECE.name }], engine: 'e2e', houses: 0 } },
];
const pushed = await call('POST', `/v6/aktionen/${aktion}/push`, { cookie, body: { commands: bodies.map((body, i) => ({ cid: `up-${i}`, body })) } });
assert.ok(pushed.json.answers.every((a) => a.verdict.t === 'accepted'));

const host = await twoBuilds(BASE);
host.publish('A');
const browser = await chromium.launch();
const context = await browser.newContext({ viewport: { width: 390, height: 844 } });
await context.addInitScript(readField);
await context.route('https://tiles.openfreemap.org/**', (r) => r.abort());
const page = await context.newPage();
const errors = [];
page.on('pageerror', (e) => errors.push(String(e)));
/** To a place by its tile, out of the menu at the bottom left. */
const tile = async (page, name) => { await page.getByRole('button', { name: 'Menü', exact: true }).click(); await page.locator('.menu-tiles.open .tile', { hasText: name }).click(); };
const build = () => page.evaluate(() => document.querySelector('meta[name=build]')?.content);
/** The person comes back to the app: it looks for a newer build. */
const comeBack = () => page.evaluate(() => dispatchEvent(new Event('visibilitychange')));
const appCaches = () => page.evaluate(async () => (await caches.keys()).filter((k) => k.startsWith('fm-app-')));
const waiting = () => page.evaluate(async () => { const r = await navigator.serviceWorker.getRegistration(); return !!r.waiting; });
const offered = page.locator('.snackbar.open', { hasText: 'neue Version' });
const updated = page.locator('.note.open', { hasText: 'Aktualisiert' });
const within = async (what, test, ms = 20000) => {
  const end = Date.now() + ms;
  // while the page starts anew there is nothing to ask
  while (!(await test().catch(() => false))) { if (Date.now() > end) assert.fail(`timed out waiting for ${what} (build ${await build().catch(() => '?')}, ${errors.join(' | ')})`); await new Promise((r) => setTimeout(r, 100)); }
};
const inAktion = () => page.evaluate(() => !!document.querySelector('.shell') && !!window.__fmMap);
const work = async () => {
  await tile(page, 'Gebiete');
  await page.locator('.page .list-item:has-text("Nordstadt")').click();
  await page.getByText('Hier verteilen').click();
  await page.waitForFunction(() => window.__field.all('houses').length > 20);
};

// 1. build A on the phone, in the Gebiet
await page.goto(`${host.base}/?debug`);
await page.getByLabel('Name').fill(handle);
await page.getByLabel('Passwort').fill('correct horse battery');
await page.locator('.start-card .btn.filled').first().click();
await page.locator('.start .list-item:has-text("Herbst")').click();
await page.waitForFunction(() => !!navigator.serviceWorker.controller);
await work();
ok(await build() === 'A' && !(await waiting()), 'the first build runs, nothing waits');
ok((await appCaches()).length === 1, 'and is kept on the device');

// 2. the next build does not arrive whole: nothing changes
host.publish('B', (dir) => appendFileSync(join(dir, 'app.css'), '\n/* B */\n'));
host.state.broken = 'app.css';
await comeBack();
await within('the new build to be asked for', async () => host.state.served.filter((f) => f === 'app.css').length > 0);
await within('it to be dropped', async () => (await appCaches()).length === 1);
ok(!(await waiting()) && !(await offered.isVisible()), 'a build with a file missing is dropped: it is not offered');
ok(!host.state.served.includes('fm_app_bg.wasm'), `what did not change is not loaded again (${[...new Set(host.state.served)].join(' ')})`);
host.state.broken = null;

// 3. no way to the server, a mark that waits on the phone, and now the build arrives: it is offered, not forced
host.cut();
const house = await page.evaluate(() => {
  const m = window.__fmMap; const f = window.__field.all('houses')[0]; const r = f.geometry.coordinates[0];
  m.jumpTo({ center: [(r[0][0] + r[2][0]) / 2, (r[0][1] + r[2][1]) / 2], zoom: 18 });
  return f.key;
});
await page.waitForTimeout(600);
await page.mouse.click(195, 422);
const marked = () => page.evaluate((k) => window.__field.state('houses', k).s === 1, house);
await within('the mark', marked);
await comeBack();
await within('the offer', () => offered.isVisible());
ok(await waiting(), 'the new build is complete on the phone and waits');
await page.waitForTimeout(11000);
ok(await build() === 'A' && await marked(), 'whoever marks keeps the build they work with');

// 4. "Jetzt aktualisieren", still without a server: the new build, and the mark is where it was
await comeBack();
await offered.getByRole('button', { name: 'Jetzt aktualisieren' }).click();
await within('the new build', async () => await build() === 'B');
await page.waitForSelector('#splash', { state: 'detached' });
const outbox = await page.evaluate(() => Object.keys(localStorage).filter((k) => k.startsWith('fm7/out/')).map((k) => localStorage.getItem(k)).join());
const [key, ...more] = new Set(outbox.match(/"h:[^"]+"/g));
ok(key && !more.length, 'the mark that was not sent is on the device after the change');
ok((await appCaches()).length === 1, 'the old build is gone');
await within('the Aktion to open again', inAktion);
ok(true, 'the Aktion opens again by itself');
ok(!(await updated.isVisible()), 'whoever tapped for it is not told again');
await work();
await within('the mark in the new build', marked);
ok(true, 'and shows the mark');
host.state.down = false;
await within('the mark to reach the server', async () => JSON.stringify((await call('GET', `/v6/aktionen/${aktion}/marks?gebiet=nordstadt`, { cookie })).json).includes(key), 90000);
ok(true, 'which goes out once the server can be reached');

// 5. nobody at work: the next build comes by itself, back into the Aktion
await page.reload();
await page.locator('.start .list-item:has-text("Herbst")').click();
await within('the Aktion', inAktion);
// out of sight it changes at once, and says so only when somebody looks
await context.addInitScript(() => Object.defineProperty(document, 'hidden', { get: () => sessionStorage.getItem('test-hidden') === '1' }));
await page.reload();
await page.locator('.start .list-item:has-text("Herbst")').click();
await within('the Aktion', inAktion);
host.publish('B2');
await comeBack();
await page.evaluate(() => { sessionStorage.setItem('test-hidden', '1'); dispatchEvent(new Event('visibilitychange')); });
await within('the build out of sight', async () => await build() === 'B2', 9000);
await within('the Aktion again', inAktion);
await page.waitForTimeout(500);
ok(!(await updated.isVisible()), 'out of sight nothing is said yet');
await page.evaluate(() => { sessionStorage.removeItem('test-hidden'); dispatchEvent(new Event('visibilitychange')); });
await within('being told', () => updated.isVisible());
ok(true, 'who comes back is told that the app changed');
await within('the word to leave', async () => !(await updated.isVisible()));
await comeBack();
await page.waitForTimeout(300);
ok(!(await updated.isVisible()), 'and only once');
// somebody comes back while the new build is only just taking over: the old one still runs and says nothing, the new one does
await page.evaluate(() => { const send = ServiceWorker.prototype.postMessage; ServiceWorker.prototype.postMessage = function (word) { setTimeout(() => send.call(this, word), 2500); }; });
host.publish('B3');
await comeBack();
await within('the change to begin', () => page.evaluate(() => sessionStorage.getItem('fm-changed') === '1'));
await comeBack();
await page.waitForTimeout(400);
ok(await build() === 'B2' && !(await updated.isVisible()), 'the build that is leaving does not say that it is the new one');
await within('the next build', async () => await build() === 'B3');
await within('being told', () => updated.isVisible());
ok(true, 'the new build says so');

host.publish('C');
await comeBack();
await within('the next build by itself', async () => await build() === 'C', 30000);
await within('the Aktion again', inAktion);
await within('being told', () => updated.isVisible());
ok(!(await offered.isVisible()), 'with nobody at work the app changes by itself, asks nothing and says so once');

// 5b. looked for by hand, in the settings: the newest is said to be the newest, without a server it says so, a build that does not arrive whole too,
// and a newer one is offered at once although the settings are open
const settings = async () => { await page.getByRole('button', { name: 'Menü', exact: true }).click(); await page.locator('.tile', { hasText: 'Einstellungen' }).click(); await page.locator(':is(.sheet.open, .shell ~ .page)').waitFor(); };
const search = () => page.locator(':is(.sheet.open, .shell ~ .page)').getByRole('button', { name: 'Nach Updates suchen' }).click();
const says = (words) => page.getByText(words, { exact: true }).first().isVisible();
await settings();
await search();
await within('"Die App ist aktuell"', () => says('Die App ist aktuell'));
ok(!(await offered.isVisible()), 'the newest build is said to be the newest');
host.state.broken = 'sw.js';
await search();
await within('the word about no connection', () => says('Keine Verbindung'));
ok(true, 'without a server the search by hand says that it cannot');
host.state.broken = null;
host.publish('C2', (dir) => appendFileSync(join(dir, 'app.css'), '\n/* C2 */\n'));
host.state.broken = 'app.css';
await search();
await within('the word about a build that is not whole', () => says('Laden abgebrochen, bitte noch einmal'));
ok(!(await waiting()), 'a build that does not arrive whole is not offered to who looked for it');
host.state.broken = null;
await page.evaluate(() => { const field = document.createElement('input'); field.id = 'typed'; field.value = 'Hinterhaus'; document.body.append(field); });
await search();
await within('the word about a filled field', () => says('Wartet: Ein Textfeld ist noch gefüllt'));
ok(await waiting() && !(await offered.isVisible()), 'a build that would cost somebody their words waits, and the person hears why');
await page.evaluate(() => document.getElementById('typed').remove());
await within('the offer', () => offered.isVisible());
ok(await build() === 'C', 'who looked for a newer build is offered it at once and changes when it suits');
ok(await says('Neue Version ist da'), 'and the settings say so');
await page.locator('.snackbar.open').getByRole('button', { name: 'Jetzt aktualisieren' }).click();
await within('C2', async () => await build() === 'C2' && await inAktion());
ok(true, 'and it changes on their tap');

// 5c. somebody reports a fault and picks a picture: the phone shows its own chooser, the app is out of sight, and is the same when they come back
const sheet = page.locator(':is(.sheet.open, .shell ~ .page)');
const hide = (yes) => page.evaluate((y) => { if (y) sessionStorage.setItem('test-hidden', '1'); else sessionStorage.removeItem('test-hidden'); dispatchEvent(new Event('visibilitychange')); }, yes);
const report = async () => { await settings(); await sheet.getByText('Problem melden').click(); await sheet.locator('.meldung-form').waitFor(); };
const title = async () => await sheet.count() ? sheet.first().getAttribute('aria-label') : null;
const leave = async () => {
  for (let now = await title(); now; now = await title()) {
    await sheet.getByRole('button', { name: 'Zurück', exact: true }).click();
    await within(`"${now}" to be left`, async () => await title() !== now);
  }
};
await report();
const chooser = page.waitForEvent('filechooser');
await sheet.locator('.list-item', { hasText: 'Screenshot' }).click();
const chosen = await chooser;
host.publish('C3');
await comeBack();
await within('C3 to wait', waiting);
await hide(true);
await page.waitForTimeout(6000);
ok(await build() === 'C2' && await sheet.locator('.meldung-form').isVisible(), 'a new build does not come while a picture is picked');
await hide(false);
await chosen.setFiles({ name: 'bild.png', mimeType: 'image/png', buffer: await page.screenshot() });
await sheet.locator('.meldung-bild img').waitFor();
await leave();
await hide(true);
await page.waitForTimeout(6000);
await hide(false);
ok(await build() === 'C2', 'nor after the page was left with a picture and no word');
await settings();
await search();
await within('the word about the Meldung', () => says('Wartet: Eine Meldung ist noch nicht gesendet'));
await leave();
await report();
await sheet.getByRole('button', { name: 'Screenshot entfernen' }).click();
await leave();
await hide(true);
await within('C3', async () => await build() === 'C3', 15000);
await hide(false);
await within('the Aktion again', inAktion);
ok(true, 'the picture was still there, and once it is taken out the build comes by itself');

// 6. two builds shortly after one another: the first takes over while the second is still loading, and the second is whole all the same
const files = () => page.evaluate(async () => Promise.all((await caches.keys()).filter((k) => k.startsWith('fm-app-')).map(async (k) => (await (await caches.open(k)).keys()).length)));
const whole = Math.max(...await files());
await work();
host.publish('D');
await comeBack();
await within('the offer of D', () => offered.isVisible());
host.publish('E', (dir) => appendFileSync(join(dir, 'app.css'), '\n/* E */\n'));
const release = host.hold('app.css');
await comeBack();
await within('E to load', async () => host.state.served.includes('app.css'));
await offered.getByRole('button', { name: 'Jetzt aktualisieren' }).click();
await within('D', async () => await build() === 'D' && await inAktion());
release();
await within('E', async () => await build() === 'E' && await inAktion(), 30000);
ok((await files()).join() === String(whole), `the build that was loading while another took over is whole on the device (${await files()} of ${whole} files)`);

// 7. a build that cannot start is not the end: the next one takes over without the app
host.publish('F', (dir) => writeFileSync(join(dir, 'fm_app.js'), 'throw new Error("damaged on purpose"); export default 0;'));
await comeBack();
await within('the damaged build', async () => await build() === 'F', 30000);
host.publish('G');
await page.reload();
await within('the repaired build', async () => await build() === 'G' && await page.evaluate(() => !document.getElementById('splash')), 30000);
ok(true, 'after a build that cannot start the next one takes over at once');

// 7b. after a fault the card stays until it is answered, somebody may want to report it; what it leads to is the new build
await page.evaluate(() => { try { window.__fmFail(); } catch { /* the fault itself */ } });
await page.locator('#crash').waitFor();
const [stopped] = await appCaches();
host.publish('G2');
await page.evaluate(async () => { await (await navigator.serviceWorker.getRegistration()).update(); });
await within('the new build to take over', async () => { const now = await appCaches(); return now.length === 1 && now[0] !== stopped; });
await page.waitForTimeout(500);
ok(await build() === 'G' && await page.locator('#crash').isVisible(), 'a new build does not take the card away');
await page.getByRole('link', { name: 'Neu laden' }).click();
await within('the build after the fault', async () => await build() === 'G2' && await page.evaluate(() => !document.getElementById('splash')), 30000);
ok(true, 'and is there after the reload');

// 8. an app from before updates were its own to take: the new build takes over in silence, what somebody writes stays, the next start is new
host.publish('old', (dir) => writeFileSync(join(dir, 'fm_app.js'), "export default async () => { document.getElementById('splash').remove(); document.body.append(document.createElement('textarea')); };"));
await comeBack();
await within('the app of old', async () => await build() === 'old' && await page.locator('textarea').isVisible(), 30000);
await page.locator('textarea').fill('Hinterhaus, zweiter Eingang');
const [before] = await appCaches();
host.publish('H');
await page.evaluate(async () => { await (await navigator.serviceWorker.getRegistration()).update(); });
await within('the new build to take over', async () => { const now = await appCaches(); return now.length === 1 && now[0] !== before; });
await page.waitForTimeout(500);
ok(await page.locator('textarea').inputValue() === 'Hinterhaus, zweiter Eingang', 'an old app is not started anew under the hands of somebody');
await page.reload();
ok(await build() === 'H', 'its next start is the new build');

// 9. the page from the copy on the device keeps its policy: a script that got in does not run, and nothing goes to a foreign place
const strange = await page.evaluate(async () => {
  const script = document.createElement('script'); script.textContent = 'window.strange = true'; document.head.append(script);
  return { ran: window.strange === true, sent: await fetch('https://example.org/').then(() => true, () => false), named: [...await new Promise((r) => { const seen = []; addEventListener('securitypolicyviolation', (e) => seen.push(e.effectiveDirective)); fetch('https://example.org/').catch(() => {}); setTimeout(() => r(seen), 300); })] };
});
ok(!strange.ran && !strange.sent && strange.named.includes('connect-src'), `a script that got in does not run and reaches nobody (${JSON.stringify(strange)})`);

// 10. somebody holds the phone still in front of a QR code: a build that waits does not close the scanner, it comes when that is done
{
  host.publish('I');
  const own = await chromium.launch({ args: ['--use-fake-device-for-media-stream', '--use-fake-ui-for-media-stream'] });
  const scan = await (await own.newContext({ viewport: { width: 390, height: 844 } })).newPage();
  const running = () => scan.evaluate(() => document.querySelector('meta[name=build]')?.content);
  await scan.goto(host.base);
  await scan.waitForFunction(() => !!navigator.serviceWorker.controller);
  await scan.getByRole('button', { name: 'QR scannen' }).click();
  await scan.locator('.scanner video.on').waitFor();
  host.publish('K');
  await scan.evaluate(() => dispatchEvent(new Event('visibilitychange')));
  await within('the new build to wait', () => scan.evaluate(async () => !!(await navigator.serviceWorker.getRegistration()).waiting));
  await scan.waitForTimeout(13000);
  ok(await running() === 'I' && await scan.locator('.scanner').isVisible(), `the scanner stays open while a new build waits (${await running()})`);
  await scan.getByRole('button', { name: 'Schließen' }).click();
  await within('the new build once it is closed', async () => await running() === 'K', 30000);
  ok(true, 'and once it is closed the new build comes by itself');
  await own.close();
}

assert.equal(errors.filter((e) => !e.includes('damaged on purpose')).length, 0, errors.join(' | '));
await browser.close();
host.close();
console.log(`update flow: ${checks} checks passed`);
