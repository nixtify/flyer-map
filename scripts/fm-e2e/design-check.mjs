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

// The rules, run in the page on what is visible now. Answers one line per breach.
function audit() {
  const out = [];
  const seen = (el) => { if (el.closest('.dialog:not(.open), [inert], .sheet:not(.open)')) return false; if (el.checkVisibility && !el.checkVisibility({ opacityProperty: true, visibilityProperty: true })) return false; const r = el.getBoundingClientRect(); const s = getComputedStyle(el); return r.width > 0 && r.height > 0 && s.visibility !== 'hidden' && s.display !== 'none' && Number(s.opacity) > 0.05 && r.bottom > 0 && r.top < innerHeight; };
  const name = (el) => `${el.tagName.toLowerCase()}${el.className && typeof el.className === 'string' ? '.' + el.className.trim().split(/\s+/).slice(0, 3).join('.') : ''}${el.getAttribute('aria-label') ? `[${el.getAttribute('aria-label')}]` : ''}`;
  const controls = 'button, summary, [role="radio"], [role="tab"], [role="switch"], a[href], input:not([type="hidden"]), select, label.accent-swatch';
  // §1.3: nothing runs out of the screen sideways
  if (document.scrollingElement.scrollWidth > innerWidth + 1) out.push(`page wider than the screen (${document.scrollingElement.scrollWidth} > ${innerWidth})`);
  for (const el of document.querySelectorAll(':is(.sheet.open, .shell ~ .page), .sheet.open .sheet-body, .page, .page-scroll, .dialog.open, .panel')) {
    if (seen(el) && el.scrollWidth > el.clientWidth + 1) out.push(`${name(el)} wider than itself (${el.scrollWidth} > ${el.clientWidth})`);
  }
  // §1.1, §1.2: a row of controls never wraps
  for (const el of document.querySelectorAll('body *')) {
    if (!seen(el)) continue;
    const s = getComputedStyle(el);
    if (s.display.includes('flex') && s.flexWrap === 'wrap' && el.querySelector(controls)) {
      const kids = [...el.children].filter(seen);
      const tops = new Set(kids.map((k) => Math.round(k.getBoundingClientRect().top)));
      out.push(`${name(el)} may wrap its controls (flex-wrap: wrap${tops.size > 1 ? `, wraps now into ${tops.size} rows` : ''})`);
    }
  }
  for (const el of document.querySelectorAll('[data-row]')) {
    if (!seen(el)) continue;
    const tops = new Set([...el.children].filter(seen).map((k) => Math.round(k.getBoundingClientRect().top)));
    if (tops.size > 1) out.push(`${name(el)} is one row but breaks into ${tops.size}`);
  }
  // §2.5: chips only up to four in a group
  for (const el of document.querySelectorAll('.chips')) {
    if (!seen(el)) continue;
    const n = [...el.querySelectorAll(':scope > .chip, :scope > * > .chip')].filter(seen).length;
    if (n > 4 && !el.matches('[data-strip]')) out.push(`${name(el)} has ${n} chips (a list from five on)`);
  }
  // §2.1: the rows of one list are equally high, kind by kind
  for (const list of document.querySelectorAll('ul.list')) {
    if (!seen(list)) continue;
    const by = new Map();
    for (const li of list.querySelectorAll(':scope > li, :scope > li > .list-item')) {
      const row = li.matches('.list-item') ? li : li.querySelector(':scope > .list-item') ?? li;
      if (!seen(row) || row !== li && li.matches('li') && li.querySelector(':scope > .list-item')) { if (row === li) continue; }
      const kind = `${row.classList.contains('two') ? 'two' : 'one'}`;
      const h = Math.round(row.getBoundingClientRect().height);
      by.set(kind, [...(by.get(kind) ?? []), h]);
    }
    for (const [kind, hs] of by) if (Math.max(...hs) - Math.min(...hs) > 2) out.push(`${name(list)}: rows of the same kind (${kind}) are ${Math.min(...hs)} to ${Math.max(...hs)} px high`);
  }
  for (const stack of document.querySelectorAll('.disclosures')) {
    const hs = [...stack.querySelectorAll('summary')].filter(seen).map((s) => Math.round(s.getBoundingClientRect().height));
    if (Math.max(...hs) - Math.min(...hs) > 2) out.push(`${name(stack)}: lines are ${Math.min(...hs)} to ${Math.max(...hs)} px high`);
  }
  // §5.3, §5.4: readable, and big enough for a thumb
  for (const el of document.querySelectorAll(controls)) {
    if (!seen(el) || el.closest('.maplibregl-ctrl, .diag-log, [aria-hidden="true"]') || el.matches('input[type="color"]')) continue;
    // a field is tapped on its whole box (the search bar), not on its line of text
    const r = (el.matches('input, select') ? el.closest('.searchbar, .field, .select-field, label') ?? el : el).getBoundingClientRect();
    if (Math.min(r.width, r.height) < 39.5) out.push(`${name(el)} is ${Math.round(r.width)}×${Math.round(r.height)} px (too small to tap)`);
  }
  // a strip of tabs is not pressed together by what stands under it
  for (const el of document.querySelectorAll('[role="tablist"]')) if (seen(el) && el.scrollHeight > el.clientHeight + 1) out.push(`${name(el)} is ${el.clientHeight} px high, its tabs need ${el.scrollHeight}`);
  // §5c of docs/ARCHITEKTUR.md: what can be done stands in the corner, at most three, at most one filled, never a red one filled
  for (const el of document.querySelectorAll('.acts')) {
    if (!seen(el)) continue;
    const acts = [...el.querySelectorAll('.act')];
    if (acts.length > 3) out.push(`${acts.length} actions in the corner (at most three)`);
    if (acts.filter((a) => a.classList.contains('main')).length > 1 || el.querySelector('.act.main.danger')) out.push('the filled action is not the one main one');
    const frame = el.closest('.page, .sheet, .panel');
    if (frame && el.offsetParent !== frame) out.push(`the actions hang in ${name(el.offsetParent ?? document.body)}, not in the corner of their page`);
  }
  const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
  const small = new Set();
  const mono = new Set();
  while (walker.nextNode()) {
    const t = walker.currentNode;
    const el = t.parentElement;
    if (!t.textContent.trim() || !el || !seen(el) || el.closest('.maplibregl-ctrl, .crash-card')) continue;
    const s = getComputedStyle(el);
    if (parseFloat(s.fontSize) < 12) small.add(`${name(el)} (${s.fontSize})`);
    if (/mono|courier|consolas/i.test(s.fontFamily) && !el.closest('.code-text, code, pre')) mono.add(name(el));
  }
  for (const x of small) out.push(`text smaller than 12 px: ${x}`);
  for (const x of mono) out.push(`fixed-width font for UI text: ${x}`);
  // §4.2: no sentences right under a heading
  // (a question before what cannot be taken back is allowed: dialogs are left out)
  for (const h of document.querySelectorAll(':is(.sheet.open, .shell ~ .page) h3, .page h3, .sheet.open h2 + p, .page h2 + p')) {
    const next = h.matches('p') ? h : h.nextElementSibling;
    if (next && next.matches('p') && seen(next) && /[a-zäöü]{3,}\. [A-ZÄÖÜ]|[a-zäöü]{3,}\.$/.test(next.textContent.trim())) out.push(`a sentence under a heading: "${next.textContent.trim().slice(0, 60)}"`);
  }
  return out;
}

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

const press = (page, name) => page.getByRole('button', { name, exact: true }).first().click();
async function menu(page) { await page.locator('.menu-btn').click(); await page.locator('.menu-tiles.open').waitFor(); }
async function place(page, label) { await menu(page); await page.locator('.tile', { hasText: label }).click(); }
async function fortschritt(page) { const search = page.locator('.top .searchbar input'); await search.click(); await search.fill('Fortschritt'); await page.locator('.search-results .list-item', { hasText: 'Fortschritt' }).first().click(); await page.locator('.bilanz-stand').waitFor(); }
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
          await step(page, `${tag} invite lead`, () => page.getByRole('radio', { name: /^Gruppenleitung/ }).click());
          await step(page, `${tag} invite made`, () => page.getByRole('button', { name: 'Code erstellen' }).click());
          await close(page);
        }
        await page.getByRole('button', { name: 'Zurück' }).click({ timeout: 2000 }).catch(() => {});
        await page.waitForTimeout(300);
      }
      await step(page, `${tag} lauf`, async () => {
        await place(page, 'Läufe');
        await page.locator('.page .list-item').first().click();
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
    await step(page, `${tag} fortschritt`, () => fortschritt(page));
    await step(page, `${tag} verlauf`, async () => {
      await page.locator('.bilanz .list-item', { hasText: 'Nordstadt' }).first().click();
      await page.locator('.zeit-plus').first().waitFor();
    });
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
