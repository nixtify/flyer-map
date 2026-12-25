// Shipping prepared map, against a made-up network and a made-up wrangler. node --test scripts/fm-karten.test.mjs
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { chmodSync, copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { after, test } from 'node:test';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const base = mkdtempSync(join(tmpdir(), 'fm-karten-'));
after(() => rmSync(base, { recursive: true }));
const put = (path, text) => { mkdirSync(dirname(path), { recursive: true }); writeFileSync(path, text); };
const program = (path, text) => { put(path, `#!/usr/bin/env bash\n${text}\n`); chmodSync(path, 0o755); };

// a copy of the scripts whose programs are the ones below; `web` is the internet: the file of an address, by its host and path
let n = 0;
function place({ workers = ['flyer-map-8-unstable'], wrangler = 'exit 0' } = {}) {
  const root = join(base, String(n++));
  for (const f of ['fm-edge-target.sh', 'fm-edge-deploy.sh', 'fm-karten-build.sh', 'fm-karten-deploy.sh']) {
    mkdirSync(join(root, 'scripts'), { recursive: true });
    copyFileSync(join(here, f), join(root, 'scripts', f));
  }
  program(join(root, 'scripts/fm-edge-live.sh'), 'exit 0');
  mkdirSync(join(root, 'fm/crates/fm-edge'), { recursive: true });
  const api = join(root, 'web/api.cloudflare.com/client/v4');
  const answer = (path, result) => put(join(api, path), JSON.stringify({ success: true, result }));
  answer('user/tokens/verify', {});
  answer('accounts', [{ id: 'acc' }]);
  mkdirSync(join(root, 'web2'), { recursive: true });
  put(join(root, 'web2/scripts'), JSON.stringify(workers ? { success: true, result: workers.map((id) => ({ id })) } : { success: false }));
  put(join(root, 'web2/subdomain'), JSON.stringify({ success: true, result: { subdomain: 'someone' } }));
  program(join(root, 'bin/curl'), `
url="\${@: -1}"; out=/dev/stdout
while [ $# -gt 0 ]; do [ "$1" != -o ] || out="$2"; shift; done
case "$url" in
  */workers/scripts) file="${root}/web2/scripts" ;;
  */workers/subdomain) file="${root}/web2/subdomain" ;;
  *) file="${root}/web/\${url#https://}" ;;
esac
[ -f "$file" ] || exit 22
cat "$file" > "$out"`);
  program(join(root, 'node_modules/.bin/wrangler'), `
case "$1 $2" in
  "d1 list") echo '[{"name":"flyer-map-8-unstable-db","uuid":"u"}]'; exit ;;
  "kv namespace") echo '[{"title":"flyer-map-8-unstable-pieces","id":"k"}]'; exit ;;
  deploy*) while [ "$1" != -c ]; do shift; done; cp "$2" "${root}/shipped.toml" ;;
esac
${wrangler}`);
  const run = (script, args, env = {}) => {
    const r = spawnSync('bash', [join(root, 'scripts', script), ...args], { encoding: 'utf8', env: { PATH: `${root}/bin:${process.env.PATH}`, LINK: 'unstable', CLOUDFLARE_API_TOKEN: 't', ...env } });
    return { code: r.status, said: r.stdout + r.stderr };
  };
  return { root, run, shipped: () => readFileSync(join(root, 'shipped.toml'), 'utf8') };
}

// ---- the app and its binding
function ship(p) {
  const built = join(p.root, 'built');
  for (const d of ['app', 'worker', 'migrations']) mkdirSync(join(built, d), { recursive: true });
  put(join(built, 'commit'), `${'a'.repeat(40)}\n`);
  return p.run('fm-edge-deploy.sh', [], { SECRETS: 'skip', BUILT: built });
}
function app(workers) {
  const p = place({ workers });
  const { code, said } = ship(p);
  assert.equal(code, 0, said);
  return p.shipped().replaceAll(p.root, '');
}
const BINDING = '\n\n[[services]]\nbinding = "KARTEN"\nservice = "flyer-map-8-unstable-karten"\n';

test('the app is bound to the map of its own link when there is one, and is otherwise shipped just the same', () => {
  const without = app(['flyer-map-8-unstable', 'flyer-map-8-karten']);
  assert.ok(without.endsWith('id = "k"\n') && !without.includes('KARTEN'), without);
  assert.equal(app(['flyer-map-8-unstable', 'flyer-map-8-unstable-karten']), without.trimEnd() + BINDING);
});

test('the app is not shipped without its map because Cloudflare did not answer', () => {
  const p = place({ workers: null });
  const { code, said } = ship(p);
  assert.equal(code, 1);
  assert.match(said, /the list of Workers cannot be read/);
  assert.ok(!existsSync(join(p.root, 'shipped.toml')));
});

// ---- the map as a Worker
const map = (root) => { put(join(root, 'karte/b/27_160.json'), '{}'); put(join(root, 'karte/s/abc'), ''); return join(root, 'karte'); };

test('the map gets no address of its own', () => {
  const p = place({ workers: ['flyer-map-8-unstable-karten'], wrangler: 'echo "+ /b/27_160.json"' });
  const { code, said } = p.run('fm-karten-deploy.sh', [map(p.root)]);
  assert.equal(code, 0, said);
  assert.match(p.shipped(), /^name = "flyer-map-8-unstable-karten"$/m);
  assert.match(p.shipped(), /^workers_dev = false\npreview_urls = false$/m);
  assert.equal(said, 'shipped: flyer-map-8-unstable-karten\n');
});
test('what goes wrong is said by its number only', () => {
  const p = place({ wrangler: `echo "+ /b/27_160.json"; echo "ERROR upload of ${'ab'.repeat(32)} failed [code: 10000]"; exit 1` });
  const { code, said } = p.run('fm-karten-deploy.sh', [map(p.root)]);
  assert.equal(code, 1);
  assert.equal(said, 'not shipped, wrangler says: [code: 10000] \n');
  const mute = place({ wrangler: 'echo "/b/27_160.json is too large"; exit 1' });
  assert.equal(mute.run('fm-karten-deploy.sh', [map(mute.root)]).said, 'not shipped, wrangler says: no code (ship it from home to see why)\n');
  assert.equal(p.run('fm-karten-deploy.sh', [join(p.root, 'scripts')]).code, 1, 'another folder is no map');
});

// ---- preparing
const md5 = (text) => createHash('md5').update(text).digest('hex');
function city({ report = 'map data of 2026-12-19', code = 0 } = {}) {
  const p = place();
  put(join(p.root, 'web/a.example/stadt/Nirgendwo.osm.pbf'), 'city');
  put(join(p.root, 'web/a.example/stadt/CHECKSUM.txt'), `${md5('x')}  Nirgendwo.osm.gz\n${md5('city')}  Nirgendwo.osm.pbf\n`);
  put(join(p.root, 'web/b.example/land.osm.pbf'), 'region');
  put(join(p.root, 'web/b.example/land.osm.pbf.md5'), `${md5('region')}  land.osm.pbf\n`);
  put(join(p.root, 'web/c.example/falsch.osm.pbf'), 'broken');
  put(join(p.root, 'web/c.example/falsch.osm.pbf.md5'), `${md5('whole')}  falsch.osm.pbf\n`);
  put(join(p.root, 'web/d.example/ohne.osm.pbf'), 'no sum');
  program(join(p.root, 'fm-city'), `f="$2"; mkdir -p "$f/s"; echo "$(cat "$1") $#: \${*:3}" >> "${p.root}/asked"; touch "$f/s/x"; echo "${report}"; echo "265862 houses in Nirgendwo"; exit ${code}`);
  const out = join(p.root, 'out');
  return { ...p, out, build: (places, env) => p.run('fm-karten-build.sh', [out], { KARTEN_ORTE: places, FM_CITY: join(p.root, 'fm-city'), ...env }) };
}
const CITY = 'https://a.example/stadt/Nirgendwo.osm.pbf';

test('several places go into one map, and nothing said names them', () => {
  const p = city();
  const { code, said } = p.build(`${CITY}\n\nhttps://b.example/land.osm.pbf 1.5 2.5 3.5 4.5\n`);
  assert.equal(code, 0, said);
  assert.equal(readFileSync(join(p.root, 'asked'), 'utf8'), 'city 2: \nregion 6: 1.5 2.5 3.5 4.5\n');
  assert.equal(said, 'place 1: map data of 2026-12-19\nplace 2: map data of 2026-12-19\n2 places prepared\n');
});
test('an extract that is broken, unknown or without a checksum is not prepared', () => {
  for (const [address, why] of [['c.example/falsch', 'not what its checksum says'], ['d.example/ohne', 'no checksum'], ['e.example/fort', 'does not load']]) {
    const p = city();
    const { code, said } = p.build(`https://${address}.osm.pbf`);
    assert.equal(code, 1);
    assert.match(said, new RegExp(`^place 1: .*${why}`));
    assert.ok(!said.includes('example') && !existsSync(join(p.root, 'asked')), said);
  }
});
test('an extract larger than the limit is refused', () => {
  const p = city();
  const { code, said } = p.build(CITY, { MOST: '3' });
  assert.equal(code, 1);
  assert.match(said, /^place 1: the extract is larger/);
  assert.equal(city().build(CITY, { MOST: '4' }).code, 0);
});
test('a place that cannot be prepared stops the run without its name', () => {
  const p = city({ report: 'Nirgendwo is torn', code: 1 });
  const { code, said } = p.build(CITY);
  assert.equal(code, 1);
  assert.match(said, /^place 1: the extract cannot be prepared/);
  assert.ok(!said.includes('Nirgendwo'), said);
  assert.equal(city().build('').code, 1, 'no place is said, too');
});
test('the workflow runs by hand from main only, keeps the token from preparing and the places from all else', () => {
  const flow = readFileSync(join(here, '../.github/workflows/karten.yml'), 'utf8').replace(/^ *#.*\n/gm, '');
  const [before, prepare, ship] = flow.split(/- name: (?:Prepare|Ship)\n/);
  assert.ok(!/ORTE|TOKEN/.test(before), 'nothing secret before it is needed');
  assert.ok(prepare.includes('secrets.FM8_KARTEN_ORTE') && !prepare.includes('TOKEN'));
  assert.ok(ship.includes('secrets.FM8_CLOUDFLARE_API_TOKEN') && !ship.includes('ORTE'));
  assert.match(before, /\non:\n {2}workflow_dispatch:\n {4}inputs:\n/);
  assert.match(before, /\npermissions:\n {2}contents: read\n\n/);
  assert.match(before, /\n {4}if: github\.ref == 'refs\/heads\/main'\n/);
  assert.deepEqual(before.match(/^ {2}\w+:$/gm), ['  workflow_dispatch:', '  karten:'], 'one trigger, one job');
  assert.ok(!flow.includes('upload-artifact'));
});
