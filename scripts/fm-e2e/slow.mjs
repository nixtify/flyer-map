// A slower device, as an honest simulation: the browser's page processes run only a part of the time, all their threads together. The
// throttle of the developer tools holds back the main thread alone, so a worker would compute at full speed and hide what it costs on a phone.
// Not slowed: the graphics process, because it draws in software here and is far slower than a real chip already.
//   const release = await slow(4); …; release();
// Checked by itself: node scripts/fm-e2e/slow.mjs 6
import { createRequire } from 'node:module';
import { Worker, isMainThread, workerData } from 'node:worker_threads';
import { pathToFileURL } from 'node:url';
import { browserProcesses } from './load.mjs';

const RUN_MS = 2; // one turn of running: short against a frame of 16 ms

const send = (pids, signal) => pids.filter((pid) => { try { process.kill(pid, signal); return true; } catch { return false; } });

if (!isMainThread && workerData?.slow) {
  const { pids, times, flag } = workerData;
  const wait = (ms) => Atomics.wait(flag, 1, 0, ms);
  while (!Atomics.load(flag, 0)) {
    send(pids, 'SIGSTOP');
    wait(RUN_MS * (times - 1));
    send(pids, 'SIGCONT');
    wait(RUN_MS);
  }
  Atomics.store(flag, 2, 1);
  Atomics.notify(flag, 2);
}

/** From now on the pages open at this moment run at a `times`-th of their speed, until the function handed back is called. */
export async function slow(times) {
  if (times <= 1) return () => {};
  const { pages: pids } = browserProcesses();
  if (!pids.length) throw new Error('no page to slow down');
  const flag = new Int32Array(new SharedArrayBuffer(12));
  const worker = new Worker(new URL(import.meta.url), { workerData: { slow: true, pids, times, flag } });
  await new Promise((ok, no) => worker.once('online', ok).once('error', no));
  const release = () => {
    process.off('exit', release);
    Atomics.store(flag, 0, 1);
    Atomics.notify(flag, 1);
    Atomics.wait(flag, 2, 0, 1000);
    send(pids, 'SIGCONT');
  };
  process.once('exit', release);
  return release;
}

/** Does it hold? The same job on a page's main thread and in a worker of it: how many times longer it takes while slowed, and after. */
export async function check(times) {
  const { chromium } = createRequire(import.meta.url)('playwright');
  const browser = await chromium.launch();
  const page = await browser.newPage();
  const work = () => page.evaluate(async () => {
    const job = () => { const from = performance.now(); let x = 0; for (let i = 0; i < 6e7; i++) x = (x * 31 + i) | 0; return [performance.now() - from, x][0]; };
    const url = URL.createObjectURL(new Blob([`const job = ${job}; onmessage = () => postMessage(job())`]));
    const worker = new Worker(url);
    const there = await new Promise((ok) => { worker.onmessage = (e) => ok(e.data); worker.postMessage(0); });
    return { main: job(), worker: there };
  });
  await work();
  const full = await work();
  const release = await slow(times);
  const held = await work();
  release();
  const after = await work();
  await browser.close();
  const by = (k, r) => r[k] / full[k];
  return { main: by('main', held), worker: by('worker', held), mainAfter: by('main', after), workerAfter: by('worker', after) };
}

if (isMainThread && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const times = Number(process.argv[2] ?? 6);
  const r = await check(times);
  console.log(`asked for ${times}: main thread ${r.main.toFixed(1)}, worker ${r.worker.toFixed(1)}; released: ${r.mainAfter.toFixed(1)}, ${r.workerAfter.toFixed(1)}`);
}
