// Flyer Map: the app, offline. One cache per build (BUILD is a hash over its files, set by scripts/fm-web-sw.mjs), filled all or nothing when
// the worker installs. The app comes whole from the cache of the build that serves the page, never half from the network: two builds do not
// mix. A new build waits beside the running one until the app says that the moment is right (`take-over`, fm-app/src/app/update.rs), or
// until the app is closed. Pieces of map are named by their bytes and never change: they are kept in a cache of their own once loaded, so a
// Gebiet seen once has its houses without network. The directory and the Aktion (/v6/, the rest of /v7/) always go to the network: what is
// true is the server's to say, and the device keeps its own edits itself.
const BUILD = '__BUILD__';
const CACHE = `fm-app-${BUILD}`;
const PIECES = 'fm-pieces';
/** Every file of the build, with the SHA-256 of its bytes. */
const FILES = __FILES__;

const sha = async (bytes) => Array.from(new Uint8Array(await crypto.subtle.digest('SHA-256', bytes)), (b) => b.toString(16).padStart(2, '0')).join('');

// A file the running build has as well is taken from there: an update loads only what changed. Everything is checked against its hash, so
// that a delivery in the middle of loading cannot mix two builds. What is kept is a plain copy under the name the app asks for: a host may
// answer with a redirect (Cloudflare's assets send /index.html on to /), and a browser refuses a redirected response for a navigation.
async function keep(cache, file, hash) {
  const request = new Request(file, { cache: 'reload' });
  // the page itself always comes new: the headers that came with it hold for the whole app, and they can change without it
  const kept = file === 'index.html' ? [] : [() => caches.match(request)];
  for (const load of [...kept, () => fetch(request)]) {
    const response = await load();
    if (!response?.ok) continue;
    const bytes = await response.arrayBuffer();
    if (await sha(bytes) !== hash) continue;
    // the host's headers stay with it (web/_headers), all but those about how the bytes travelled and for whom
    const headers = new Headers(response.headers);
    for (const name of ['content-encoding', 'content-length', 'transfer-encoding', 'vary']) headers.delete(name);
    return cache.put(request, new Response(bytes, { headers }));
  }
  throw new Error(`${file}: missing, or not of this build`);
}

self.addEventListener('install', (event) => {
  // one file missing fails the install: the old build stays, and the next look tries again
  event.waitUntil(caches.open(CACHE)
    .then((c) => Promise.all(Object.entries(FILES).map(([file, hash]) => keep(c, file, hash))))
    .catch(async (e) => { await caches.delete(CACHE); throw e; }));
});

self.addEventListener('message', (event) => {
  if (event.data === 'take-over') self.skipWaiting();
});

self.addEventListener('activate', (event) => {
  event.waitUntil((async () => {
    // an even newer build may be loading into its cache right now: then the next one that takes over clears up
    if (!self.registration.installing) {
      const old = (await caches.keys()).filter((k) => k.startsWith('fm-app-') && k !== CACHE);
      await Promise.all(old.map((k) => caches.delete(k)));
    }
    await self.clients.claim();
  })());
});

self.addEventListener('fetch', (event) => {
  const request = event.request;
  if (request.method !== 'GET') return;
  const url = new URL(request.url);
  if (url.origin !== location.origin) return;
  if (url.pathname.startsWith('/v7/pieces/')) {
    event.respondWith(caches.open(PIECES).then(async (c) => {
      const hit = await c.match(request);
      if (hit) return hit;
      const fresh = await fetch(request);
      if (fresh.ok) await c.put(request, fresh.clone());
      return fresh;
    }));
    return;
  }
  if (url.pathname.startsWith('/v6/') || url.pathname.startsWith('/v7/')) return;
  if (request.mode === 'navigate') {
    const index = new URL('index.html', self.registration.scope).href;
    event.respondWith(caches.match(index, { cacheName: CACHE }).then((hit) => hit || fetch(request)));
    return;
  }
  event.respondWith(caches.match(request, { cacheName: CACHE, ignoreSearch: true }).then((hit) => hit || fetch(request)));
});
