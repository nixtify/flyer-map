// The background thread: starts fm-derive (its own small WebAssembly) and passes on what it is asked, so the map never waits for the work.
// Jobs with an `id` are answered: { id, x, y, answer? } the piece of a cell (no `answer`: the made-up source) with { id, bytes, name },
// { id, kind: 'ground', place, names, ring, pieces } a Gebiet from its pieces with { id, ground } (JSON text), { id, kind: 'tile', z, x, y }
// a tile of the map with { id, bytes }, what goes wrong with { id, error }, and
// { id, kind: 'codes', rgba, width } a picture of the camera with { id, codes } (the texts of the QR codes in it).
// A worker that can go on no longer says { lost: true }.
// Told without an answer: { kind: 'mark', place, houses, streets }, { kind: 'show', places }, { kind: 'lift', place }.
import init, { codes, derive, made_up, name_of, Table } from './fm_derive.js';

const ready = init().then(() => new Table());

function whole(parts) {
  const all = new Uint8Array(parts.reduce((n, p) => n + p.length, 0));
  let at = 0;
  for (const p of parts) { all.set(p, at); at += p.length; }
  return all;
}

const told = {
  mark: (table, d) => table.mark(d.place, d.houses, d.streets),
  show: (table, d) => table.show(d.places),
  lift: (table, d) => table.lift(d.place),
};

self.onmessage = async (e) => {
  const d = e.data;
  try {
    const table = await ready;
    if (told[d.kind]) {
      told[d.kind](table, d);
    } else if (d.kind === 'ground') {
      const parts = d.pieces.map((b) => new Uint8Array(b));
      self.postMessage({ id: d.id, ground: table.ground(d.place, d.names, new Uint32Array(parts.map((p) => p.length)), whole(parts), d.ring) });
    } else if (d.kind === 'tile') {
      const bytes = table.tile(d.z, d.x, d.y);
      self.postMessage({ id: d.id, bytes: bytes.buffer }, [bytes.buffer]);
    } else if (d.kind === 'codes') {
      self.postMessage({ id: d.id, codes: codes(new Uint8Array(d.rgba), d.width) });
    } else {
      const bytes = d.answer ? derive(new Uint8Array(d.answer), d.x, d.y) : made_up(d.x, d.y);
      const name = name_of(bytes);
      self.postMessage({ id: d.id, bytes: bytes.buffer, name }, [bytes.buffer]);
    }
  } catch (err) {
    // Rust stopped in the middle of its work: what it holds can no longer be trusted, and the app starts another worker
    if (err instanceof WebAssembly.RuntimeError) return self.postMessage({ lost: true });
    if (d.id !== undefined) self.postMessage({ id: d.id, error: String(err?.message ?? err) });
  }
};
