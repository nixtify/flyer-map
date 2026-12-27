// The design manifest (docs/MANIFEST-DESIGN.md, §8), checked in a browser on the try-out Aktion: every page, sheet and window on a phone
// of 360 and 390 px and a desktop of 1280 px, light and dark. Fails on what the manifest forbids and names where.
//   node scripts/fm-e2e/design-check.mjs              (needs dist-fm: scripts/fm-web-build.sh --release)
//   SHOTS=/some/dir node scripts/fm-e2e/design-check.mjs   also keeps a screenshot of every view
//   ONLY=360 node scripts/fm-e2e/design-check.mjs          one width, light only
import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';
import { createServer } from 'node:http';
import { readFile } from 'node:fs/promises';
import { extname, join, normalize } from 'node:path';
import { audit } from './audit.mjs';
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
const browser = await chromium.launch({ args: ['--use-fake-device-for-media-stream', '--use-fake-ui-for-media-stream'] });
const found = [];
let views = 0;

async function open(width, height, persona, dark, language = 'de') {
  const touch = width < 600;
  const context = await browser.newContext({ viewport: { width, height }, hasTouch: touch, isMobile: touch, colorScheme: dark ? 'dark' : 'light' });
  const page = await context.newPage();
  await page.goto(`${base}?debug&sprache=${language}`);
  await page.waitForSelector('#splash', { state: 'detached' });
  await page.getByText(persona, { exact: true }).first().click();
  await page.waitForFunction(() => window.__fmMap && document.querySelector('.map canvas'));
  await page.waitForTimeout(900);
  return { context, page };
}

/** The first screen where a server answers and nobody is signed in: joining with an invitation, and its QR scanner. */
async function joining(width, height, dark, tag, language = 'de') {
  const context = await browser.newContext({ viewport: { width, height }, hasTouch: width < 600, isMobile: width < 600, colorScheme: dark ? 'dark' : 'light', serviceWorkers: 'block' });
  const page = await context.newPage();
  await page.route('**/v6/**', (route) => route.fulfill({ status: 401, contentType: 'application/json', body: '{}' }));
  // the camera as the step wants it: the one of the browser, one still being asked for, one refused, or one that sees a foreign code
  await page.addInitScript((other) => {
    const real = navigator.mediaDevices.getUserMedia.bind(navigator.mediaDevices);
    navigator.mediaDevices.getUserMedia = (wanted) => {
      if (window.camera === 'asked') return new Promise(() => {});
      if (window.camera === 'refused') return Promise.reject(new DOMException('', 'NotAllowedError'));
      if (window.camera !== 'other') return real(wanted);
      const canvas = Object.assign(document.createElement('canvas'), { width: 640, height: 480 });
      const c = canvas.getContext('2d');
      const draw = () => {
        c.setTransform(1, 0, 0, 1, 0, 0); c.fillStyle = '#ffffff'; c.fillRect(0, 0, 640, 480);
        c.setTransform(300 / other.side, 0, 0, 300 / other.side, 170, 90); c.fillStyle = '#000000'; c.fill(new Path2D(other.path));
      };
      draw(); setInterval(draw, 100);
      return Promise.resolve(canvas.captureStream(10));
    };
  }, codePath(OTHER_CODE));
  await page.goto(`${base}?debug&sprache=${language}`);
  await page.waitForSelector('#splash', { state: 'detached' });
  await step(page, `${tag} join`, async () => {
    await page.locator('.join-actions').waitFor();
    await page.locator('.start-card input[placeholder="ABCDE-FGHJK"]').fill('abcdefghjk');
    await page.locator('.join-actions').scrollIntoViewIfNeeded();
  });
  await step(page, `${tag} scanner`, async () => {
    await page.locator('.join-actions .btn').first().click();
    await page.locator('.scanner video.on').waitFor();
  });
  for (const [camera, ready] of [['asked', '.scanner .loading'], ['refused', '.scanner-says.failed .btn'], ['other', '.scanner-says:not(.failed) p:not(:empty)']]) {
    await step(page, `${tag} scanner ${camera}`, async () => {
      await page.keyboard.press('Escape');
      await page.locator('.scanner').waitFor({ state: 'detached' });
      await page.evaluate((c) => { window.camera = c; }, camera);
      await page.locator('.join-actions .btn').first().click();
      await page.locator(ready).waitFor();
    });
  }
  await context.close();
}

/** The start screen of a deployment nobody has set up yet, with the answers a server would give. */
async function setup(width, height, dark) {
  const touch = width < 600;
  const context = await browser.newContext({ viewport: { width, height }, hasTouch: touch, isMobile: touch, colorScheme: dark ? 'dark' : 'light' });
  const page = await context.newPage();
  const answer = { open: true, missing: ['SEAL_KEY', 'SETUP_KEY_SHA256'] };
  await page.route('**/v6/me', (r) => r.fulfill({ status: 401, json: {} }));
  await page.route('**/v6/setup', (r) => r.fulfill({ json: answer }));
  await page.goto(`${base}?debug&sprache=de`);
  await page.waitForSelector('#splash', { state: 'detached' });
  return { context, page, answer };
}

/** One view: reached and checked, or named as not reached (the check goes on with the next). */
async function step(page, where, go) {
  try {
    await go();
    await check(page, where);
  } catch (e) {
    found.push(`${where}: not reached (${String(e.message).split('\n')[0].slice(0, 120)})`);
    await page.keyboard.press('Escape').catch(() => {});
  }
}

async function check(page, where) {
  await page.waitForTimeout(450);
  views++;
  const breaches = await page.evaluate(audit);
  for (const b of breaches) found.push(`${where}: ${b}`);
  if (SHOTS) await page.screenshot({ path: `${SHOTS}/design-${where.replace(/[^a-z0-9]+/gi, '-')}.png` });
}

// (the others of the try-out mark as the dice fall: now and then nobody has yet, and the page says so where the list of who marked is to be judged)
const marked = (page) => page.locator('ul[aria-label="Wer hat wie viel"] .list-item').first().waitFor();
const press = (page, name) => page.getByRole('button', { name, exact: true }).first().click();
async function menu(page) { await page.locator('.menu-btn').click(); await page.locator('.menu-tiles.open').waitFor(); }
async function place(page, label) { await menu(page); await page.locator('.tile', { hasText: label }).click(); }
async function fortschritt(page) { const search = page.locator('.top .searchbar input'); await search.click(); await search.fill('Fortschritt'); await page.locator('.hits .list-item', { hasText: 'Fortschritt' }).first().click(); await page.locator('.bilanz-stand').first().waitFor(); }
async function close(page) { for (let i = 0; i < 8 && (i === 0 || await page.locator(':is(.sheet.open, .page, .search-page)').count()); i++) { await page.keyboard.press('Escape'); await page.waitForTimeout(250); } }

/** The help (closed, a question open, searched, nothing found) and the way to install on each device; ends in the settings again. */
async function helpViews(page, tag, words) {
  const sheet = page.locator(':is(.sheet.open, .shell ~ .page)');
  await step(page, `${tag} help`, async () => { await sheet.getByRole('button', { name: words.help ?? 'Hilfe', exact: true }).click(); await sheet.locator('.disclosures').first().waitFor(); });
  // every question, further down than the screen reaches too
  for (const s of await sheet.locator('summary').all()) {
    const box = await s.evaluate((el) => ({ high: el.getBoundingClientRect().height, wide: el.scrollWidth > el.clientWidth + 1, text: el.textContent }));
    if (box.high > 58 || box.wide) found.push(`${tag} help: "${box.text}" does not fit into one line`);
  }
  await step(page, `${tag} help open`, () => sheet.locator('summary', { hasText: words.question }).click());
  await step(page, `${tag} help search`, () => sheet.getByRole('searchbox', { name: words.field }).fill('link'));
  await step(page, `${tag} help none`, async () => { await sheet.getByRole('searchbox', { name: words.field }).fill(words.nothing); await sheet.locator('.search-none').waitFor(); });
  await page.keyboard.press('Escape');
  await step(page, `${tag} install`, () => sheet.getByRole('button', { name: words.install }).click());
  for (const device of ['iPhone', 'iPad', 'Android', 'PC']) await step(page, `${tag} install ${device}`, () => sheet.getByRole('radio', { name: device }).click());
  for (let i = 0; i < 2; i++) { await sheet.getByRole('button', { name: words.back, exact: true }).click(); await page.waitForTimeout(250); }
}

// inviting on the smallest screen, and with large letters on a common one: two tiles beside each other instead of four, nothing cut off
for (const [width, height, letters] of [[320, 568, 16], [360, 780, 24], [320, 640, 24], [568, 320, 16], [780, 360, 16]]) {
  const { context, page } = await open(width, height, 'Leitung der Aktion', false);
  await page.evaluate((px) => { document.documentElement.style.fontSize = `${px}px`; }, letters);
  const tag = `${width}, letters ${letters}`;
  await place(page, 'Team');
  await step(page, `${tag} invite`, () => page.locator('.page').getByRole('button', { name: 'Einladen' }).click());
  await step(page, `${tag} invite made`, () => page.getByRole('button', { name: 'QR-Code zeigen' }).click());
  await close(page);
  await close(page);
  await page.getByRole('button', { name: 'Zurück' }).click({ timeout: 2000 }).catch(() => {});
  await step(page, `${tag} laeufe`, () => place(page, 'Läufe'));
  await step(page, `${tag} lauf`, async () => { await page.locator('ul[aria-label="Gerade unterwegs"] .list-text').first().click(); await marked(page); });
  await step(page, `${tag} lauf qr`, () => page.locator('.lauf-join button:not([aria-busy])', { hasText: 'QR-Code zeigen' }).click());
  await context.close();
}

// ONLY=360 checks one width, light only (for Gegenproben)
const SIZES = process.env.ONLY ? [[Number(process.env.ONLY), 800]] : [[360, 780], [390, 844], [1280, 800]];
for (const [width, height] of SIZES) {
  for (const dark of process.env.ONLY ? [false] : [false, true]) {
    const tag = `${width}${dark ? '-dark' : ''}`;
    const phone = width < 600;
    const { context, page } = await open(width, height, 'Leitung der Aktion', dark);
    await step(page, `${tag} map`, async () => {});
    if (phone) {
      await step(page, `${tag} menu`, () => menu(page));
      await close(page);
      await step(page, `${tag} search`, () => page.locator('.searchbar input').click());
      await close(page);
      for (const label of ['Gebiete', 'Läufe', 'Team']) {
        await step(page, `${tag} page ${label}`, () => place(page, label));
        if (label === 'Team') {
          await step(page, `${tag} invite`, () => page.locator('.page').getByRole('button', { name: 'Einladen' }).click());
          await step(page, `${tag} invite lead`, () => page.getByRole('radio', { name: 'Leitung' }).click());
          await step(page, `${tag} invite made`, () => page.getByRole('button', { name: 'QR-Code zeigen' }).click());
          await close(page);
        }
        await page.getByRole('button', { name: 'Zurück' }).click({ timeout: 2000 }).catch(() => {});
        await page.waitForTimeout(300);
      }
      await step(page, `${tag} lauf`, async () => {
        await place(page, 'Läufe');
        await page.locator('.page .list-item').first().click();
        await marked(page);
      });
      await close(page);
    } else {
      for (const label of ['Gebiete', 'Läufe', 'Team']) await step(page, `${tag} panel ${label}`, async () => {
        // the button of the open list closes it
        const button = page.locator('.rail-nav').getByRole('button', { name: label });
        if (await button.getAttribute('aria-current') !== 'page') await button.click();
        await page.locator('.panel').waitFor();
      });
      await step(page, `${tag} invite`, () => page.locator('.panel').getByRole('button', { name: 'Einladen' }).click());
      await close(page);
    }
    // the search: before anything is typed (with something opened last), what it finds, and nothing
    const field = page.getByRole('searchbox', { name: 'Suchen oder Befehl' });
    await step(page, `${tag} search recent`, async () => { await field.click(); await page.locator('.hits').waitFor(); });
    for (const words of ['nord', 'weg 1', 'xyzzy']) await step(page, `${tag} search ${words}`, () => field.fill(words));
    await page.keyboard.press('Escape');
    await page.waitForTimeout(250);
    // correcting an ended Lauf, and the parts of the page of a Gruppe
    const list = async (label) => { if (phone) await place(page, label); else { const b = page.locator('.rail-nav').getByRole('button', { name: label }); if (await b.getAttribute('aria-current') !== 'page') await b.click(); await page.locator('.panel').waitFor(); } };
    await step(page, `${tag} lauf edit`, async () => { await list('Läufe'); await page.locator('ul[aria-label="Beendet"] .list-item').first().click(); await press(page, 'Lauf bearbeiten'); });
    await step(page, `${tag} lauf edit back`, () => page.locator('.stack').getByRole('switch').click());
    await step(page, `${tag} lauf delete`, () => press(page, 'Lauf löschen'));
    await close(page);
    const open1 = async (part) => { await list('Gebiete'); await page.locator('.heading-btn').first().click(); if (part) await page.locator('.gruppe-sheet .list-item', { hasText: part }).click(); };
    await step(page, `${tag} gruppe`, () => open1());
    for (const part of ['Personen', 'Mitglieder dürfen', 'Gruppenlink', 'Gebiete']) {
      await close(page);
      await step(page, `${tag} gruppe ${part}`, () => open1(part));
      if (part === 'Personen') await step(page, `${tag} gruppe person`, () => page.locator('ul[aria-label="Personen"] .list-item').nth(1).click());
      if (part === 'Personen') await step(page, `${tag} gruppe person remove`, () => press(page, 'Person entfernen'));
      if (part === 'Gruppenlink') {
        await step(page, `${tag} gruppe link made`, () => press(page, 'Link erstellen'));
        await step(page, `${tag} gruppe link renew`, () => press(page, 'Link erneuern'));
      }
    }
    await close(page);
    await step(page, `${tag} gruppe edit`, async () => { await open1(); await press(page, 'Gruppe bearbeiten'); });
    await step(page, `${tag} gruppe delete`, () => press(page, 'Gruppe löschen'));
    await close(page);
    await step(page, `${tag} fortschritt`, () => fortschritt(page));
    await step(page, `${tag} fortschritt nach tag`, () => page.locator('.bilanz').getByRole('button', { name: 'Nach Tag' }).click());
    await page.locator('.bilanz').getByRole('button', { name: 'Nach Tag' }).click();
    await step(page, `${tag} verlauf`, async () => {
      await page.locator('.bilanz .list-item', { hasText: 'Nordstadt' }).first().click();
      await page.locator('.zeit-plus').first().waitFor();
    });
    await step(page, `${tag} läufe auf der karte`, async () => {
      await page.getByRole('button', { name: 'Läufe auf der Karte' }).click();
      await page.locator('.farbig .zeitleiste').waitFor();
    });
    if (phone) await step(page, `${tag} ein lauf auf der karte`, () => page.locator('.zeitleiste button.zeit').nth(1).click());
    else await page.getByRole('button', { name: 'Läufe auf der Karte' }).click();
    await step(page, `${tag} auswertung`, async () => {
      await close(page);
      await fortschritt(page);
      await page.locator('.bilanz').getByRole('button', { name: 'Auswertung' }).click();
    });
    await step(page, `${tag} auswertung gebiete`, () => page.locator('.bilanz').getByRole('radio', { name: 'Gebiete' }).click());
    await step(page, `${tag} auswertung einsammeln`, () => page.locator('.bilanz').getByRole('radio', { name: 'Einsammeln' }).click());
    await step(page, `${tag} verlauf gemeldet`, async () => {
      await close(page);
      await fortschritt(page);
      await page.locator('.bilanz').getByRole('radio', { name: 'Einsammeln' }).click();
      await page.locator('.bilanz .list-item', { hasText: 'Ost 2' }).click();
      await page.locator('.zeit-plus').first().waitFor();
    });
    await close(page);
    await step(page, `${tag} settings`, () => (phone ? place(page, 'Einstellungen') : page.getByRole('button', { name: 'Einstellungen' }).first().click()));
    await helpViews(page, tag, { question: 'Wie fange ich an?', field: 'Hilfe durchsuchen', nothing: 'xylophon', install: 'Als App installieren', back: 'Zurück' });
    await step(page, `${tag} settings low`, () => page.getByRole('region', { name: 'Konto' }).locator('li').last().scrollIntoViewIfNeeded());
    if (dark) {
      await step(page, `${tag} settings black contrast`, async () => {
        await page.getByRole('switch', { name: 'OLED-Schwarz' }).click();
        await page.getByRole('switch', { name: 'Mehr Kontrast' }).click();
      });
      await page.getByRole('switch', { name: 'OLED-Schwarz' }).click();
      await page.getByRole('switch', { name: 'Mehr Kontrast' }).click();
    }
    // a phone has a tile for the Aktion, a desktop the row in the settings
    await step(page, `${tag} aktion`, async () => {
      if (!phone) return page.getByRole('button', { name: 'Aktion', exact: true }).click();
      await close(page);
      await place(page, 'Aktion');
    });
    await step(page, `${tag} aktion changed`, async () => {
      await page.getByRole('radiogroup', { name: 'Verteilen' }).getByRole('radio', { name: 'Beendet' }).click();
      await page.getByLabel('Anfang').fill('2026-12-29');
      await page.getByLabel('Ende', { exact: true }).fill('2026-12-10');
    });
    // (by the way back: Escape in a date field is the field's)
    await page.getByRole('button', { name: 'Zurück' }).click();
    await page.waitForTimeout(300);
    await close(page);
    if (phone) await place(page, 'Einstellungen');
    else await page.getByRole('button', { name: 'Einstellungen' }).first().click();
    await step(page, `${tag} diag Status`, () => page.locator(':is(.sheet.open, .shell ~ .page)').getByRole('button', { name: /^Diagnose/ }).first().click());
    for (const tab of ['Engine', 'Sync', 'Netz', 'Karte', 'Markieren', 'Log']) await step(page, `${tag} diag ${tab}`, () => page.locator('.diag-tabs').getByRole('tab', { name: tab }).click());
    await close(page);
    await context.close();
    // marking, as a member: the card of the marker, the bench and its rows
    await joining(width, height, dark, tag);
    const m = await open(width, height, 'Mitglied', dark);
    await step(m.page, `${tag} marker`, () => press(m.page, 'Markieren'));
    await step(m.page, `${tag} bench`, async () => {
      await m.page.locator('.marker-card').getByRole('button', { name: /^Nordstadt/ }).click();
      await m.page.locator('.marker-card').getByRole('button', { name: /^Ohne Lauf/ }).click();
      await m.page.waitForSelector('.bench-paint');
    });
    await step(m.page, `${tag} bench status`, () => m.page.locator('.bench-paint').click());
    await m.page.keyboard.press('Escape');
    await step(m.page, `${tag} bench tools`, () => m.page.locator('.bench-tool').click());
    await m.context.close();
    // the first setup of a deployment: the secrets it lacks, then the form
    const s = await setup(width, height, dark);
    await step(s.page, `${tag} setup secrets`, () => s.page.locator('.start-card .list-item').first().waitFor());
    await step(s.page, `${tag} setup form`, () => { s.answer.missing = []; return press(s.page, 'Weiter'); });
    await step(s.page, `${tag} setup form wrong`, async () => {
      for (const [label, value] of Object.entries({ Einrichtungsschlüssel: 'x', Organisation: 'Verein', 'Erste Aktion': 'Herbst', Anmeldename: 'a!', Passwort: 'kurz', 'Passwort wiederholen': 'lang' })) await s.page.getByLabel(label).first().fill(value);
      await press(s.page, 'Einrichten');
      await s.page.locator('.field.bad').first().waitFor();
    });
    await step(s.page, `${tag} setup form end`, () => s.page.getByRole('button', { name: 'Einrichten', exact: true }).scrollIntoViewIfNeeded());
    await s.context.close();
  }
}

// English has to fit into the same places (manifest §4.6); it grows with the screens whose words are in i18n/
if (!process.env.ONLY || process.env.ONLY === '360') {
  const { context, page } = await open(360, 780, 'Leitung der Aktion', false, 'en');
  const said = async (where, sel, words) => {
    const text = await page.locator(sel).first().evaluate((el) => el.getAttribute('aria-label') ?? el.textContent);
    if (text.trim() !== words) found.push(`${where}: says "${text.trim()}", not "${words}"`);
  };
  await step(page, '360-en map', () => said('360-en map', '.searchbar input', 'Search or command'));
  await step(page, '360-en menu', () => menu(page));
  await close(page);
  for (const [i, words] of ['Runs', 'Areas', 'Team'].entries()) {
    await step(page, `360-en page ${words}`, async () => {
      await menu(page);
      await page.locator('.tile').nth(i).click();
      await said(`360-en page ${words}`, '.page-title', words);
    });
    await page.locator('.page-back').click();
    await page.waitForTimeout(300);
  }
  await step(page, '360-en search', async () => {
    await page.locator('.top .searchbar input').click();
    await said('360-en search', '.hits ul[aria-label="Commands"] .list-headline', 'Start run');
    await page.locator('.top .searchbar input').fill('nord');
  });
  await close(page);
  await step(page, '360-en settings', async () => {
    await menu(page);
    await page.locator('.tile', { hasText: 'Settings' }).click();
    await said('360-en settings', '.page-title', 'Settings');
  });
  await step(page, '360-en settings low', () => page.getByRole('region', { name: 'Account' }).locator('li').last().scrollIntoViewIfNeeded());
  await close(page);
  await step(page, '360-en aktion', async () => {
    await place(page, 'Campaign');
    await said('360-en aktion', '.page-title', 'Campaign');
  });
  await close(page);
  await place(page, 'Settings');
  await helpViews(page, '360-en', { help: 'Help', question: 'How do I start?', field: 'Search help', nothing: 'xylophone', install: 'Install as an app', back: 'Back' });
  await context.close();
  await joining(360, 780, false, '360-en', 'en');
}

await browser.close();
server.close();
const unique = [...new Set(found)];
if (unique.length) {
  console.log(`design check: ${unique.length} breaches of the manifest in ${views} views`);
  for (const f of unique) console.log(`  ${f}`);
  process.exit(1);
}
console.log(`design check: ${views} views, no breach of the manifest`);
