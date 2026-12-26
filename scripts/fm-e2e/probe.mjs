// Chromium as a slowed-down phone, with the built app (dist-fm, or another build: DIST=/path) served to it: what measure.mjs,
// measure-city.mjs, measure-map.mjs and measure-phones.mjs share.
import { readField } from './field.mjs';
import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';
import { createServer } from 'node:http';
import { readFile } from 'node:fs/promises';
import { extname, join, normalize } from 'node:path';

const { chromium } = createRequire(import.meta.url)('playwright');
const DIST = process.env.DIST ?? fileURLToPath(new URL('../../dist-fm/', import.meta.url));
/** How many times slower than this machine (4: Lighthouse's "mid-tier mobile"). */
export const SLOW = Number(process.env.SLOW ?? 4);
const TYPES = { '.html': 'text/html; charset=utf-8', '.js': 'text/javascript', '.mjs': 'text/javascript', '.css': 'text/css', '.wasm': 'application/wasm', '.svg': 'image/svg+xml', '.png': 'image/png' };
/** Serves the app and starts the browser. `open` starts the try-out Aktion as a persona on a phone's screen. */
export async function launch({ size, scale = 1 } = {}) {
  const [width, height] = (size ?? '390x844').split('x').map(Number);
  const server = createServer(async (req, res) => {
    const path = normalize(decodeURIComponent(new URL(req.url, 'http://x').pathname)).replace(/^(\.\.[/\\])+/, '');
    const file = join(DIST, path.endsWith('/') ? `${path}index.html` : path);
    let body;
    try { body = await readFile(file); } catch { res.writeHead(404).end(); return; }
    res.writeHead(200, { 'content-type': TYPES[extname(file)] ?? 'application/octet-stream' }).end(body);
  });
  await new Promise((r) => server.listen(0, '127.0.0.1', r));
  const base = `http://127.0.0.1:${server.address().port}/`;
  const browser = await chromium.launch();

  /** A phone of its own with nothing loaded yet: it knows `__field` and notes the long tasks. */
  async function fresh() {
    const context = await browser.newContext({ viewport: { width, height }, deviceScaleFactor: scale, hasTouch: true, isMobile: true });
    await context.addInitScript(readField);
    const page = await context.newPage();
    const errors = [];
    page.on('pageerror', (e) => errors.push(String(e)));
    // every task of the main thread longer than 50 ms, from the start
    await page.addInitScript(() => {
      window.__long = [];
      new PerformanceObserver((l) => { for (const e of l.getEntries()) window.__long.push({ at: e.startTime, ms: e.duration }); }).observe({ type: 'longtask', buffered: true });
    });
    return { context, page, errors };
  }

  async function open(persona, query = '?debug', before = null) {
    const { context, page, errors } = await fresh();
    if (before) await page.addInitScript(before);
    await page.goto(base + query);
    await page.waitForSelector('#splash', { state: 'detached' });
    const clicked = performance.now();
    await page.getByText(persona, { exact: true }).first().click();
    await page.waitForFunction(() => window.__fmMap && document.querySelector('.map canvas'), null, { timeout: 120000 });
    const startMs = performance.now() - clicked;
    await page.waitForTimeout(900);
    const cdp = await context.newCDPSession(page);
    await cdp.send('Emulation.setCPUThrottlingRate', { rate: SLOW });
    return { context, page, cdp, errors, startMs };
  }
  return { base, fresh, open, close: async () => { await browser.close(); server.close(); } };
}

export const median = (xs) => [...xs].sort((a, b) => a - b)[Math.floor(xs.length / 2)];
