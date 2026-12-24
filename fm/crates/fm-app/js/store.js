// The device's large store: IndexedDB, one object store of texts by key. What the app keeps of an Aktion (its copy of the server's state)
// can be many megabytes, more than localStorage holds; the outbox stays in localStorage, which is written at once.
let opened = null;

function db() {
  if (!opened) {
    opened = new Promise((resolve, reject) => {
      const req = indexedDB.open('fm7', 1);
      req.onupgradeneeded = () => req.result.createObjectStore('kept');
      req.onsuccess = () => {
        const d = req.result;
        // another tab with a newer app: let it upgrade, open again next time
        d.onversionchange = () => { d.close(); opened = null; };
        resolve(d);
      };
      req.onerror = () => { opened = null; reject(req.error); };
      req.onblocked = () => { opened = null; reject(new Error('blocked')); };
    });
  }
  return opened;
}

function ask(mode, act) {
  return db().then((d) => new Promise((resolve, reject) => {
    let tx;
    try { tx = d.transaction('kept', mode); } catch (e) {
      // the browser closed the connection (iOS does, after a while in the background): the next one asks for a new one
      opened = null;
      throw e;
    }
    const req = act(tx.objectStore('kept'));
    // a write counts once its transaction is committed, not when the request succeeds
    tx.oncomplete = () => resolve(req.result ?? null);
    tx.onerror = () => reject(tx.error);
    tx.onabort = () => reject(tx.error ?? new Error('abort'));
  }));
}

const starting = (prefix) => IDBKeyRange.bound(prefix, prefix + '￿');

export function supported() {
  return typeof indexedDB === 'object' && indexedDB !== null;
}

export function put(key, text) {
  return ask('readwrite', (s) => s.put(text, key));
}

// Put `text` under `key` and take away the keys in `gone`: both or neither.
export function swap(gone, key, text) {
  return ask('readwrite', (s) => { for (const k of gone) s.delete(k); return s.put(text, key); });
}

export function removeAll(gone) {
  return ask('readwrite', (s) => { let last; for (const k of gone) last = s.delete(k); return last ?? {}; });
}

// The keys that start with `prefix`, without what they hold.
export function keys(prefix) {
  return ask('readonly', (s) => s.getAllKeys(starting(prefix)));
}

export function get(key) {
  return ask('readonly', (s) => s.get(key)).then((v) => (typeof v === 'string' ? v : null));
}

export function remove(key) {
  return ask('readwrite', (s) => s.delete(key));
}

// Every key that starts with `prefix` (what one person kept on this device).
export function removePrefix(prefix) {
  return ask('readwrite', (s) => s.delete(starting(prefix)));
}
