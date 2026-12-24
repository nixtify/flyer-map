// The background thread: derives the piece of a cell and reads QR codes with fm-derive (its own small WebAssembly), so the map never waits.
// In: { id, x, y, answer? } (answer: the bytes of the source's answer; none for the made-up source). Out: { id, bytes, name } or { id, error }.
// Or: { id, kind: 'ground', names, ring, pieces } (a Gebiet from its pieces, checked and cut). Out: { id, ground } (JSON text).
// Or: { id, kind: 'codes', rgba, width } (a picture of the camera). Out: { id, codes } (the texts of the QR codes in it).
import init, { codes, derive, ground, made_up, name_of } from './fm_derive.js';

const ready = init();
self.onmessage = async (e) => {
  const { id, x, y, answer } = e.data;
  try {
    await ready;
    if (e.data.kind === 'codes') {
      self.postMessage({ id, codes: codes(new Uint8Array(e.data.rgba), e.data.width) });
      return;
    }
    if (e.data.kind === 'ground') {
      const parts = e.data.pieces.map((b) => new Uint8Array(b));
      const all = new Uint8Array(parts.reduce((n, p) => n + p.length, 0));
      let at = 0;
      for (const p of parts) { all.set(p, at); at += p.length; }
      self.postMessage({ id, ground: ground(e.data.names, new Uint32Array(parts.map((p) => p.length)), all, e.data.ring) });
      return;
    }
    const bytes = answer ? derive(new Uint8Array(answer), x, y) : made_up(x, y);
    const name = name_of(bytes);
    self.postMessage({ id, bytes: bytes.buffer, name }, [bytes.buffer]);
  } catch (err) {
    self.postMessage({ id, error: String(err?.message ?? err) });
  }
};
