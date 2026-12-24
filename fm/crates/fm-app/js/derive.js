// The main thread's side of the background thread (web/derive-worker.js): one worker, started when first needed, jobs by number.
let worker = null;
let next = 0;
const waiting = new Map();
let lost = () => {};

function start() {
  if (worker) return worker;
  worker = new Worker(new URL('/derive-worker.js', location.href), { type: 'module' });
  worker.onmessage = (e) => {
    if (e.data.lost) return end();
    const job = waiting.get(e.data.id);
    if (!job) return;
    waiting.delete(e.data.id);
    if (e.data.error) job.reject(new Error(e.data.error));
    else job.resolve(e.data);
  };
  worker.onerror = (e) => { e.preventDefault(); end(); };
  return worker;
}

// A worker that cannot start or dies fails every job it holds; the next job starts a new one, which knows no Gebiet any more.
function end() {
  const failed = [...waiting.values()];
  waiting.clear();
  worker.terminate();
  worker = null;
  lost();
  for (const job of failed) job.reject(Object.assign(new Error('worker'), { lost: true }));
}

function ask(job, handed = []) {
  return new Promise((resolve, reject) => {
    const id = next++;
    waiting.set(id, { resolve, reject });
    start().postMessage({ id, ...job }, handed);
  });
}

export function supported() {
  return typeof Worker === 'function';
}

/** cb(): the worker died, and with it every Gebiet laid out there. */
export function onLost(cb) { lost = cb; }

// answer: the bytes of the source's answer, or null for the made-up source. Resolves to { bytes, name }.
export async function derive(answer, x, y) {
  const copy = answer?.slice();
  const { bytes, name } = await ask({ x, y, answer: copy?.buffer }, copy ? [copy.buffer] : []);
  return { bytes: new Uint8Array(bytes), name };
}

// The pieces of a Gebiet (Uint8Arrays, a view into the app's memory: copied here), their names and the outline (JSON). Resolves to the
// Gebiet as JSON text: its houses and streets, and the derivation that made them. It is laid out for the map at `place`.
export async function ground(place, names, ring, pieces) {
  const copies = pieces.map((p) => p.slice().buffer);
  return (await ask({ kind: 'ground', place, names, ring, pieces: copies }, copies)).ground;
}

/** A tile of the map (an ArrayBuffer). */
export async function tile(z, x, y) {
  return worker ? (await ask({ kind: 'tile', z, x, y })).bytes : new ArrayBuffer(0);
}

// Told to a worker that runs; one that does not run has nothing laid out. The lists are views into the app's memory: copied here, because
// posting a view would copy all the memory behind it.
export function mark(place, houses, streets) { worker?.postMessage({ kind: 'mark', place, houses: houses.slice(), streets: streets.slice() }); }
export function show(places) { worker?.postMessage({ kind: 'show', places: places.slice() }); }
export function lift(place) { worker?.postMessage({ kind: 'lift', place }); }

// The texts of the QR codes in a picture of the camera (RGBA bytes, handed over: nothing is copied). Resolves to a list.
export async function codes(rgba, width) {
  return (await ask({ kind: 'codes', rgba: rgba.buffer, width }, [rgba.buffer])).codes;
}
