// Stands in front of the local server and serves the app itself, so that a check can publish a newer build while a phone is using the old
// one: `publish` puts a build there, `down` cuts the way to the server (the app's files still come), `broken` names a file
// that does not come, `hold` one that takes its time.
import { execFileSync } from 'node:child_process';
import { cpSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { createServer, request } from 'node:http';
import { connect } from 'node:net';
import { tmpdir } from 'node:os';
import { extname, join, normalize } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = fileURLToPath(new URL('../../', import.meta.url));
const TYPES = { '.html': 'text/html; charset=utf-8', '.js': 'text/javascript', '.mjs': 'text/javascript', '.css': 'text/css', '.wasm': 'application/wasm', '.svg': 'image/svg+xml', '.png': 'image/png', '.webmanifest': 'application/manifest+json' };

export async function twoBuilds(upstream) {
  const { hostname, port } = new URL(upstream);
  const work = mkdtempSync(join(tmpdir(), 'fm-builds-'));
  const state = { build: null, down: false, broken: null, held: null, served: [] };
  const sockets = new Set();
  // the server knows its own address only: requests carry it instead of this one
  const outgoing = (headers) => ({ ...headers, host: `${hostname}:${port}`, ...(headers.origin ? { origin: upstream } : {}) });

  /** The built app under another name: `change` may write to its folder, then its service worker is made as the build does it. */
  function publish(name, change = () => {}) {
    const dir = join(work, name);
    cpSync(join(ROOT, 'dist-fm'), dir, { recursive: true });
    writeFileSync(join(dir, 'index.html'), readFileSync(join(dir, 'index.html'), 'utf8').replace('<head>', `<head><meta name="build" content="${name}">`));
    change(dir);
    rmSync(join(dir, 'sw.js'));
    execFileSync('node', [join(ROOT, 'scripts/fm-web-sw.mjs'), dir, join(ROOT, 'fm/crates/fm-app/web-sw/sw.js')]);
    state.build = dir;
    state.served = [];
  }

  const server = createServer(async (req, res) => {
    const path = normalize(decodeURIComponent(new URL(req.url, 'http://x').pathname));
    if (/^\/v[67]\//.test(path)) {
      if (state.down) return req.socket.destroy();
      const on = request({ hostname, port, path: req.url, method: req.method, headers: outgoing(req.headers) }, (from) => { res.writeHead(from.statusCode, from.headers); from.pipe(res); });
      on.on('error', () => res.destroy());
      return req.pipe(on);
    }
    const file = path === '/' ? 'index.html' : path.slice(1);
    state.served.push(file);
    if (file === state.held?.file) await state.held.until;
    if (file === state.broken) return res.writeHead(500).end();
    try { res.writeHead(200, { 'content-type': TYPES[extname(file)] ?? 'application/octet-stream' }).end(readFileSync(join(state.build, file))); } catch { res.writeHead(404).end(); }
  });
  server.on('upgrade', (req, socket, head) => {
    if (state.down) return socket.destroy();
    const on = connect(Number(port), hostname, () => {
      on.write(`${req.method} ${req.url} HTTP/1.1\r\n${Object.entries(outgoing(req.headers)).map(([k, v]) => `${k}: ${v}`).join('\r\n')}\r\n\r\n`);
      on.write(head); on.pipe(socket); socket.pipe(on);
    });
    for (const [a, b] of [[on, socket], [socket, on]]) { a.on('error', () => b.destroy()); a.on('close', () => b.destroy()); }
    sockets.add(socket);
  });
  await new Promise((r) => server.listen(0, '127.0.0.1', r));
  return {
    base: `http://localhost:${server.address().port}`, state, publish,
    /** Let a file wait until the function this answers is called: a build that is still loading. */
    hold(file) { let release; state.held = { file, until: new Promise((r) => { release = r; }) }; return () => { state.held = null; release(); }; },
    /** Cut the way to the server, with the connections that stand. */
    cut() { state.down = true; for (const s of sockets) s.destroy(); sockets.clear(); },
    close() { for (const s of sockets) s.destroy(); server.closeAllConnections(); server.close(); rmSync(work, { recursive: true, force: true }); },
  };
}
