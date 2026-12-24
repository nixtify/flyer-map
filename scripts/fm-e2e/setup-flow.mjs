// The first setup in a browser against the real server on workerd (run by scripts/fm-edge-local.sh first of all, while there is no
// Organisation): the secrets are made in the app, a wrong key is refused, then one form makes the account, the Organisation and the Aktion.
// Afterwards nobody is offered it any more.
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { createRequire } from 'node:module';

const { chromium } = createRequire(import.meta.url)('playwright');
const { BASE, SETUP_KEY } = process.env;
let checks = 0;
const ok = (c, what) => { checks++; assert.ok(c, what); };
const browser = await chromium.launch();
const errors = [];
async function open() {
  const context = await browser.newContext({ viewport: { width: 390, height: 844 }, permissions: ['clipboard-read', 'clipboard-write'] });
  const page = await context.newPage();
  page.on('pageerror', (e) => errors.push(String(e)));
  page.on('console', (m) => { if (/panicked|Content Security Policy/.test(m.text())) errors.push(m.text()); });
  return { context, page };
}
const start = async (page) => { await page.goto(`${BASE.replace('127.0.0.1', 'localhost')}/?debug`); await page.waitForSelector('#splash', { state: 'detached' }); };
const button = (page, name) => page.getByRole('button', { name, exact: true });

// 1. a deployment without its secrets: this server has them, so its answer is given for it until they are "entered"
const { context, page } = await open();
let entered = false;
await page.route('**/v6/setup', (r) => (entered ? r.continue() : r.fulfill({ json: { open: true, missing: ['SEAL_KEY', 'SETUP_KEY_SHA256'] } })));
await start(page);
const row = (name) => page.locator('.start-card .list-item', { hasText: name });
await row('SEAL_KEY').waitFor();
ok((await page.getByLabel('Anmeldename').count()) === 0, 'no form before the server has its secrets');
const copied = async (item) => { await item.click(); await page.waitForTimeout(150); return page.evaluate(() => navigator.clipboard.readText()); };
const seal = await copied(row('SEAL_KEY'));
const hash = await copied(row('SETUP_KEY_SHA256'));
const key = await copied(row('Für den nächsten Schritt'));
ok(Buffer.from(seal, 'base64url').length === 32, 'the seal key is 32 bytes');
ok(Buffer.from(key, 'base64url').length === 32 && key !== seal, 'so is the setup key, another one');
ok(createHash('sha256').update(key).digest('hex') === hash, 'Cloudflare gets the hash of the setup key');
await button(page, 'Weiter').click();
await page.getByText('Noch nicht angekommen').waitFor();
// the phone loads the page again while the person is at Cloudflare: the secrets are the same ones
await start(page);
ok((await copied(row('SEAL_KEY'))) === seal, 'the secrets outlive a reload of the tab');
entered = true;
await button(page, 'Weiter').click();

// 2. the form: the key is there already, but this server has another one
await page.getByLabel('Anmeldename').waitFor();
ok((await page.getByLabel('Einrichtungsschlüssel').inputValue()) === key, 'the key made here is filled in');
const fill = async (fields) => { for (const [label, value] of Object.entries(fields)) await page.getByLabel(label).first().fill(value); };
await fill({ Organisation: 'Verein Anfang', 'Erste Aktion': 'Herbst', Anmeldename: 'Anna', Passwort: 'correct horse battery', 'Passwort wiederholen': 'correct horse batterx' });
ok(await button(page, 'Einrichten').isDisabled(), 'two different passwords do not go out');
await fill({ 'Passwort wiederholen': 'correct horse battery' });
await button(page, 'Einrichten').click();
await page.getByText('Der Einrichtungsschlüssel stimmt nicht.').waitFor();
ok(true, 'a wrong key is refused');
await fill({ Einrichtungsschlüssel: SETUP_KEY });
await button(page, 'Einrichten').click();
await page.locator('.start .list-item', { hasText: 'Herbst' }).waitFor();
ok(await page.getByText('Hallo Anna').isVisible(), 'signed in as the owner, with the first Aktion');
ok((await page.evaluate(() => sessionStorage.length)) === 0, 'the secrets are gone from the tab');
await page.locator('.start .list-item', { hasText: 'Herbst' }).click();
await page.waitForSelector('.shell');
await context.close();

// 3. somebody else, later: signing in, no setup; and the owner gets in with name and password
const later = await open();
await start(later.page);
await later.page.getByLabel('Passwort').waitFor();
ok((await later.page.getByLabel('Einrichtungsschlüssel').count()) === 0, 'the setup is offered to nobody any more');
await later.page.getByLabel('Name').fill('anna');
await later.page.getByLabel('Passwort').fill('correct horse battery');
await later.page.locator('.start-card .btn.filled').first().click();
await later.page.locator('.start .list-item', { hasText: 'Herbst' }).waitFor();
ok(true, 'the owner signs in on another device');
await browser.close();
assert.deepEqual(errors, []);
console.log(`setup flow: ${checks} checks passed`);
