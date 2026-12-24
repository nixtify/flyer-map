// What the map costs, whatever machine it runs on: the same journey of the camera, frame by frame, and what each frame asked of the
// processor and of the graphics chip. What measure-map.mjs counts with. Frame rates of a headless browser say nothing about a phone (WebGL is
// drawn in software here); the work does: script time per frame, draw calls, vertices, bytes sent to the chip, and the processor time of
// the browser's graphics process, which in software rendering does everything a real chip would do.
import { readdirSync, readFileSync } from 'node:fs';

const TICK = 100; // clock ticks a second (Linux, getconf CLK_TCK)

function processes() {
  const out = new Map();
  for (const pid of readdirSync('/proc').filter((d) => /^\d+$/.test(d))) {
    try {
      const stat = readFileSync(`/proc/${pid}/stat`, 'utf8');
      const rest = stat.slice(stat.lastIndexOf(')') + 2).split(' ');
      out.set(+pid, { parent: +rest[1], cpuMs: ((+rest[11] + +rest[12]) * 1000) / TICK, args: readFileSync(`/proc/${pid}/cmdline`, 'utf8') });
    } catch { /* ended meanwhile */ }
  }
  return out;
}

/** The browser's processes started by this one: the graphics process and those that draw pages (with their workers). */
export function browserProcesses() {
  const all = processes();
  const mine = (pid) => { for (let p = pid; p > 1; p = all.get(p)?.parent ?? 0) if (p === process.pid) return true; return false; };
  const of = (type) => [...all].filter(([pid, p]) => p.args.includes(`--type=${type}`) && mine(pid));
  const sum = (list) => list.reduce((n, [, p]) => n + p.cpuMs, 0);
  const [gpu, pages] = [of('gpu-process'), of('renderer')];
  return { gpuMs: sum(gpu), pageMs: sum(pages), pages: pages.map(([pid]) => pid) };
}

/** Counts, from now on, what the map draws. Before the map is made (`addInitScript`). */
export function countGl() {
  const gl = (window.__gl = { calls: 0, vertices: 0, bytes: 0 });
  const P = WebGL2RenderingContext.prototype;
  for (const [name, count] of [['drawElements', 1], ['drawArrays', 2], ['drawElementsInstanced', 1], ['drawArraysInstanced', 2]]) {
    const real = P[name];
    P[name] = function (...a) { gl.calls++; gl.vertices += a[count]; return real.apply(this, a); };
  }
  for (const name of ['bufferData', 'bufferSubData']) {
    const real = P[name];
    P[name] = function (...a) { const d = a[name === 'bufferData' ? 1 : 2]; gl.bytes += typeof d === 'number' ? 0 : d?.byteLength ?? 0; return real.apply(this, a); };
  }
}

/** Counts the frames of the map and the script time in each. Once the map stands. */
export const watchFrames = (page) => page.evaluate(() => {
  const m = window.__fmMap;
  if (m.__watched) return;
  m.__watched = true;
  window.__frames = [];
  const real = m._render;
  m._render = function (...a) { const t = performance.now(); const r = real.apply(this, a); window.__frames.push(performance.now() - t); return r; };
});

const pick = (xs, q) => { const s = [...xs].sort((a, b) => a - b); return s.length ? s[Math.min(s.length - 1, Math.floor(s.length * q))] : 0; };

/** One step of the camera a frame along `path` (a list of [lng, lat, zoom]); what that cost, per frame. */
export async function journey(page, path) {
  const before = browserProcesses();
  const r = await page.evaluate(async (path) => {
    const m = window.__fmMap; const gl = window.__gl;
    const frame = () => new Promise((ok) => requestAnimationFrame(ok));
    window.__frames = []; const start = { ...gl }; const gaps = [];
    // one movement, not many: the app works on `moveend`, which a finger causes once
    const fire = m.fire; m.fire = function (e, ...a) { return (e?.type ?? e) === 'moveend' ? this : fire.call(this, e, ...a); };
    let last = performance.now();
    for (const [lng, lat, zoom] of path) { m.jumpTo({ center: [lng, lat], zoom }); await frame(); const t = performance.now(); gaps.push(t - last); last = t; }
    m.fire = fire;
    return { frames: window.__frames, gaps, gl: { calls: gl.calls - start.calls, vertices: gl.vertices - start.vertices, bytes: gl.bytes - start.bytes } };
  }, path);
  const after = browserProcesses();
  const n = path.length;
  const round = (x, d = 1) => +x.toFixed(d);
  return {
    scriptMs: round(pick(r.frames, 0.5), 2), scriptP95: round(pick(r.frames, 0.95), 2), scriptMax: round(Math.max(...r.frames), 1),
    gapP50: round(pick(r.gaps, 0.5)), gapP95: round(pick(r.gaps, 0.95)), gapMax: round(Math.max(...r.gaps)),
    calls: round(r.gl.calls / n), vertices: Math.round(r.gl.vertices / n), kbUp: round(r.gl.bytes / n / 1024),
    gpuMs: round((after.gpuMs - before.gpuMs) / n, 2), pageMs: round((after.pageMs - before.pageMs) / n, 2),
  };
}
