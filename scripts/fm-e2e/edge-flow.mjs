// Flyer Map 7 on workerd (scripts/fm-edge-local.sh): the directory of 6 in front, the Aktion of 7 in a real Durable Object with SQLite,
// sockets, the beat as a timer, pieces of map in Workers KV. Everything over real HTTP and WebSockets.
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import WebSocket from 'ws';

const base = process.env.BASE ?? 'http://127.0.0.1:8797';
const SETUP_KEY = process.env.SETUP_KEY ?? 'local-setup-key';
const PASSWORD = 'correct horse battery';
let checks = 0;
const ok = (cond, what) => { checks++; assert.ok(cond, what); };
const is = (actual, expected, what) => { checks++; assert.deepEqual(actual, expected, `${what}: got ${JSON.stringify(actual)}`); };
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

async function call(method, path, { body, raw, cookie, headers = {} } = {}) {
  const h = { ...headers };
  if (cookie) h.cookie = cookie;
  if (method !== 'GET' && !h.origin) h.origin = base;
  if (body !== undefined) h['content-type'] = 'application/json';
  const res = await fetch(base + path, { method, headers: h, body: raw ?? (body === undefined ? undefined : JSON.stringify(body)) });
  const bytes = Buffer.from(await res.arrayBuffer());
  let json = null; try { json = JSON.parse(bytes.toString()); } catch { /* not JSON */ }
  const set = res.headers.get('set-cookie');
  return { status: res.status, json, bytes, cookie: set ? set.split(';')[0] : null, headers: res.headers };
}

// the stamp of a device (fm_domain::clock): wall in base 36, counter, node
let counter = 0;
const stamp = (node) => `${Date.now().toString(36).padStart(11, '0')}-${(counter++ % 1000).toString(36).padStart(4, '0')}-${node}`;
let cid = 0;
const command = (body) => ({ cid: `e2e-${Date.now().toString(36)}-${cid++}`, body });

function socket(aktion, cookie) {
  const ws = new WebSocket(`${base.replace('http', 'ws')}/v6/aktionen/${aktion}/live`, { headers: { cookie, origin: base } });
  const inbox = [];
  ws.on('message', (data) => inbox.push(JSON.parse(String(data))));
  const closed = new Promise((resolve) => ws.on('close', (code) => resolve(code)));
  const opened = new Promise((resolve, reject) => {
    ws.on('open', resolve);
    ws.on('unexpected-response', (_q, res) => reject(new Error(`handshake answered ${res.statusCode}`)));
    ws.on('error', reject);
  });
  const send = (msg) => ws.send(JSON.stringify({ v: 14, msg }));
  return { ws, inbox, closed, opened, send };
}
async function until(what, test, ms = 12000) {
  const end = Date.now() + ms;
  for (;;) {
    const got = test();
    if (got) return got;
    if (Date.now() > end) assert.fail(`timed out waiting for ${what}`);
    await sleep(25);
  }
}
// what stands in the database of the local server, past the server itself (`D1_STATE`: where it lies; against a real instance there is none)
const LOCAL = process.env.D1_STATE;
const sql = (command) => {
  const root = fileURLToPath(new URL('../..', import.meta.url));
  const args = ['d1', 'execute', 'DB', '-c', 'wrangler.toml', '--local', '--persist-to', LOCAL, '--json', '--command', command];
  return JSON.parse(execFileSync(`${root}/node_modules/.bin/wrangler`, args, { cwd: `${root}/fm/crates/fm-edge`, encoding: 'utf8' }))[0].results;
};
const of = (inbox, t) => inbox.filter((f) => f.msg.t === t).map((f) => f.msg);
const entries = (inbox) => of(inbox, 'entries').flatMap((m) => m.entries);

// 1. the directory of 6: an Organisation, an Aktion, a member of the Gruppe "nord" by invitation
// a name of its own on every run: against a real instance (not a fresh local one) the flow runs again
const KIM = `kim-${Date.now().toString(36)}`;
const made = await call('POST', '/v6/organisations', { body: { name: 'Verein (Test)', owner: { handle: KIM, display_name: 'Kim', password: PASSWORD } }, headers: { 'x-setup-key': SETUP_KEY } });
is(made.status, 201, 'organisation');
const owner = made.cookie, org = made.json.organisation.id;
const aktion = (await call('POST', '/v6/aktionen', { body: { org_id: org, name: 'Herbst' }, cookie: owner })).json.aktion.id;
const invite = await call('POST', '/v6/invites', { body: { role: 'member', scope: { kind: 'gruppe', org, aktion, gruppe: 'nord' }, label: 'Nord' }, cookie: owner });
const member = (await call('POST', '/v6/invites/redeem', { body: { code: invite.json.code, display_name: 'Mio' } })).cookie;
ok(member, 'the member joined');

// 2. the Aktion: commands over HTTP are answered once stored
const ring = [[13.005, 51.205], [13.008, 51.205], [13.008, 51.207], [13.005, 51.207], [13.005, 51.205]];
const furnish = await call('POST', `/v6/aktionen/${aktion}/push`, { cookie: owner, body: { commands: [
  command({ t: 'gruppe', gruppe: { id: 'nord', name: 'Nord', color: 0, base_rev: 0 } }),
  command({ t: 'gebiet', gebiet: { id: 'a1', art: 'austeilen', gruppe: 'nord', name: 'Nordstadt', ring, base_rev: 0 } }),
] } });
is(furnish.status, 200, 'push answered');
is(furnish.json.answers.map((a) => a.verdict.t), ['accepted', 'accepted'], 'both commands accepted');
is((await call('POST', `/v6/aktionen/${aktion}/push`, { cookie: member, body: { commands: [command({ t: 'gruppe', gruppe: { id: 'x', name: 'X', color: 0, base_rev: 0 } })] } })).json.answers[0].verdict.reason.code, 'forbidden', 'a member makes no Gruppe');
const snap = await call('GET', `/v6/aktionen/${aktion}/snapshot`, { cookie: member });
ok(snap.json.world.gebiete.a1, 'the member sees the Gebiet');

// 3. two devices on sockets: the beat gathers what they send and stores it as one
const kim = socket(aktion, owner), mio = socket(aktion, member);
await Promise.all([kim.opened, mio.opened]);
const hello = await until('hello', () => of(mio.inbox, 'hello')[0]);
is([hello.pace_ms, hello.you.access.grants[0].role], [4000, 'member'], 'hello with the beat and the rights');
kim.send({ t: 'subscribe' });
mio.send({ t: 'subscribe' });
await until('both subscribed', () => of(kim.inbox, 'presence').some((p) => p.online.length === 2));
const sent = Date.now();
mio.send({ t: 'commands', commands: [command({ t: 'marks', gebiet: 'a1', marks: [{ key: 'h:1', status: 'completed', op: stamp('mio') }, { key: 'h:2', status: 'later', op: stamp('mio') }] })] });
kim.send({ t: 'commands', commands: [command({ t: 'marks', gebiet: 'a1', marks: [{ key: 'h:3', status: 'not-deliverable', op: stamp('kim') }] })] });
const answered = await until('answers with the beat', () => of(mio.inbox, 'answers')[0]);
const waited = Date.now() - sent;
is(answered.answers[0].verdict.t, 'accepted', 'marks accepted');
await until('kim hears mio', () => entries(kim.inbox).some((e) => e.event.t === 'mark-set' && e.event.key === 'h:1'));
const heads = new Set([...of(kim.inbox, 'answers'), answered].map((a) => a.head));
is(heads.size, 1, 'both devices answered with the same position: one beat, one row');
ok(waited <= 4600, `answered within one beat (${waited} ms)`);
console.log(`  answer after ${waited} ms (beat 4000 ms)`);
const progress = await until('progress after the beat', () => of(kim.inbox, 'progress').find((p) => p.tallies.a1 && p.tallies.a1.houses.some((n) => n > 0)));
is(progress.tallies.a1.houses, [0, 1, 1, 1], 'how far the Gebiet is, told to who may read it');

// the other task of the same Gebiet: the owner collects at a house that is distributed; Mio, whose Gruppe only distributes there, learns nothing
const collected = await call('POST', `/v6/aktionen/${aktion}/push`, { cookie: owner, body: { commands: [command({ t: 'marks', gebiet: 'a1!e', marks: [{ key: 'h:1', status: 'later', op: stamp('kim') }] })] } });
is(collected.json.answers[0].verdict.t, 'accepted', 'marked for collecting');
const sheetOf = async (sheet, cookie) => (await call('GET', `/v6/aktionen/${aktion}/marks?gebiet=${sheet}`, { cookie }));
const statusOf = (r) => r.json.tail.map((e) => e.event).findLast((e) => e.key === 'h:1')?.status;
is([statusOf(await sheetOf('a1', owner)), statusOf(await sheetOf('a1!e', owner))], ['completed', 'later'], 'one house, two tasks, two marks');
is((await sheetOf('a1!e', member)).status, 403, 'who distributes does not read what is collected');
ok(!entries(mio.inbox).some((e) => e.event.gebiet === 'a1!e'), 'nor hears of it');

// 4. pieces of map in Workers KV: named by their bytes, written by who may draw, read by anyone who can name them. The edge checks the name
//    and the head of a piece, not the whole of it (10 ms of CPU); a device reads a piece whole when it loads it.
const jsonPiece = Buffer.from(JSON.stringify({ v: 1, cell: { x: 433, y: 2560 }, engine: 'e2e', streets: [], houses: [] }));
// the same in the format of today: head, engine, cell (433, 2560 as varints of twice the number), no names, no streets, no houses
const piece = Buffer.from([...Buffer.from('FMK'), 2, 3, ...Buffer.from('e2e'), 0xe2, 0x06, 0x80, 0x28, 0, 0, 0]);
const name = createHash('sha256').update(piece).digest('hex');
is((await call('PUT', `/v7/pieces/${name}`, { raw: piece, cookie: member })).status, 403, 'a member uploads no map');
is((await call('PUT', `/v7/pieces/${name}`, { raw: piece })).status, 401, 'nor does nobody');
is((await call('PUT', `/v7/pieces/${'0'.repeat(64)}`, { raw: piece, cookie: owner })).status, 422, 'bytes that are not their name');
const headless = Buffer.from(JSON.stringify({ cell: { x: 433, y: 2560 }, v: 1, engine: 'e2e', streets: [], houses: [] }));
is((await call('PUT', `/v7/pieces/${createHash('sha256').update(headless).digest('hex')}`, { raw: headless, cookie: owner })).status, 422, 'bytes of their name without the head of a piece');
const notPiece = Buffer.from('{"x":1}');
const notPieceName = (await import('node:crypto')).createHash('sha256').update(notPiece).digest('hex');
is((await call('PUT', `/v7/pieces/${notPieceName}`, { raw: notPiece, cookie: owner })).status, 422, 'bytes of the right name that are no piece');
is((await call('PUT', `/v7/pieces/${name}`, { raw: piece, cookie: owner })).status, 201, 'uploaded');
is((await call('PUT', `/v7/pieces/${name}`, { raw: piece, cookie: owner })).status, 200, 'the same again writes nothing');
const got = await call('GET', `/v7/pieces/${name}`);
is(got.headers.get('x-content-type-options'), 'nosniff', 'and is never taken for anything but data');
is(got.headers.get('content-type'), 'application/octet-stream', 'bytes');
const jsonName = createHash('sha256').update(jsonPiece).digest('hex');
is((await call('PUT', `/v7/pieces/${jsonName}`, { raw: jsonPiece, cookie: owner })).status, 201, 'a device without the update still uploads the old format');
is((await call('GET', `/v7/pieces/${jsonName}`)).headers.get('content-type'), 'application/json', 'which the network packs on its way');
// too much is not read to the end, whether the request says how much it brings or not
const much = Buffer.alloc(9 * 1024 * 1024, 32);
// (one byte too many: wrangler's own proxy trips over an answer while it is still sending)
const flowing = (mb) => new ReadableStream({ start(c) { c.enqueue(Buffer.alloc(mb * 1024 * 1024 + 1, 32)); c.close(); } });
const send = async (method, path, body, cookie) => (await fetch(base + path, { method, body, duplex: 'half', headers: { origin: base, 'content-type': 'application/json', ...(cookie ? { cookie } : {}) } })).status;
is(await send('PUT', `/v7/pieces/${name}`, much, owner), 413, 'a piece too large');
is(await send('PUT', `/v7/pieces/${name}`, flowing(8), owner), 413, 'a piece too large that does not say so');
is(await send('POST', '/v6/session/password', much), 413, 'a sign-in too large');
is(await send('POST', '/v6/session/password', flowing(2)), 413, 'a sign-in too large that does not say so');
ok(got.status === 200 && got.bytes.equals(piece), 'read back without signing in, byte for byte');
ok(got.headers.get('cache-control').includes('immutable'), 'and kept for good');
is((await call('GET', '/v7/pieces/abc')).status, 404, 'what is not a name');
// prepared map: only for who may draw, since it says where a group works; what is not there is a 404, and the device asks the map source
const shelf = JSON.parse(process.env.SHELF);
is((await call('GET', `/v7/karte/${shelf.list}`)).status, 401, 'a stranger does not learn what is prepared');
is((await call('GET', `/v7/karte/${shelf.list}`, { cookie: member })).status, 403, 'nor does a member');
const list = await call('GET', `/v7/karte/${shelf.list}`, { cookie: owner });
is([list.status, list.headers.get('cache-control')], [200, 'private, no-store'], 'who draws reads the list, and nothing on the way keeps it');
const prepared = list.json.cells[shelf.cell];
const file = await call('GET', `/v7/karte/s/${prepared.name}`, { cookie: owner });
ok(createHash('sha256').update(file.bytes).digest('hex') === prepared.name, 'and the piece it names, byte for byte');
is(file.headers.get('x-content-type-options'), 'nosniff', 'as data');
is((await call('GET', '/v7/karte/b/9999_9999.json', { cookie: owner })).status, 404, 'nothing prepared there');
is((await call('GET', '/v7/karte/index.html', { cookie: owner })).status, 404, 'no other file has a path');
is((await call('PUT', `/v7/karte/${shelf.list}`, { raw: piece, cookie: owner })).status, 405, 'and nobody writes there');

// 5. the map pinned: the rules of the Aktion take exactly the cells of the outline
const pinned = await call('POST', `/v6/aktionen/${aktion}/push`, { cookie: owner, body: { commands: [command({ t: 'map-pin', gebiet: 'a1', base_rev: 1, map: { pins: [{ cell: { x: 433, y: 2560 }, name }], engine: 'e2e', houses: 0 } })] } });
is(pinned.json.answers[0].verdict.t, 'accepted', 'map pinned');
await until('the pin reaches the member', () => entries(mio.inbox).some((e) => e.event.t === 'gebiet-set' && e.event.gebiet.map?.pins?.[0]?.name === name));

// 6. the object sleeps with the devices connected, and wakes for the next frame
console.log('  waiting for the Durable Object to sleep (12 s)');
await sleep(12_000);
mio.inbox.splice(0);
mio.send({ t: 'commands', commands: [command({ t: 'marks', gebiet: 'a1', marks: [{ key: 'h:4', status: 'completed', op: stamp('mio') }] })] });
await until('answer after the sleep', () => of(mio.inbox, 'answers')[0]);
await until('news after the sleep (the sockets kept who they are)', () => entries(kim.inbox).some((e) => e.event.key === 'h:4'));

// 7. a guest of a Lauf: let in by a link, sees and marks where the Lauf is, and is out when it ends
const push = (cookie, ...commands) => call('POST', `/v6/aktionen/${aktion}/push`, { cookie, body: { commands: commands.map(command) } });
await push(owner, { t: 'gebiet', gebiet: { id: 'a2', art: 'austeilen', gruppe: 'nord', name: 'Hafen', ring, base_rev: 0 } });
is((await push(member, { t: 'run-start', run: { id: 'l1', gebiet: 'a1', persons: 2, join: 'privat' } })).json.answers[0].verdict.t, 'accepted', 'a member starts a private Lauf, open by link');
const toLauf = { role: 'guest', scope: { kind: 'lauf', org, aktion, lauf: 'l1' }, max_uses: 3 };
is((await call('POST', '/v6/invites', { body: { ...toLauf, scope: { ...toLauf.scope, lauf: 'l9' } }, cookie: member })).status, 403, 'nobody is let into a Lauf that is not there');
const link = await call('POST', '/v6/invites', { body: toLauf, cookie: member });
is(link.status, 201, 'who started it hands out the link');
const joined = await call('POST', '/v6/invites/redeem', { body: { code: link.json.code, display_name: 'Gast' } });
const gast = joined.cookie;
is([joined.status, joined.json.me.grants.length, joined.json.me.grants[0].role], [200, 1, 'guest'], 'the guest is in');
const theirs = (await call('GET', `/v6/aktionen/${aktion}/snapshot`, { cookie: gast })).json;
is([Object.keys(theirs.world.gebiete), Object.keys(theirs.world.gruppen)], [['a1'], []], 'and sees the Gebiet of the Lauf, nothing else');
is([(await sheetOf('a1', gast)).status, (await sheetOf('a2', gast)).status, (await sheetOf('a1!e', gast)).status], [200, 404, 403], 'reads its sheet and no other');
is((await call('GET', `/v6/aktionen/${aktion}/people`, { cookie: gast })).status, 403, 'nor who else is there');
is((await call('POST', '/v6/invites', { body: toLauf, cookie: gast })).status, 403, 'and brings nobody along');
is((await call('GET', `/v6/aktionen/${aktion}/guest?lauf=l1`, { cookie: owner })).status, 404, 'the question of the directory is no route for a device');
const phone = socket(aktion, gast);
await phone.opened;
phone.send({ t: 'subscribe' });
phone.send({ t: 'commands', commands: [
  command({ t: 'marks', gebiet: 'a1', marks: [{ key: 'h:7', status: 'completed', op: stamp('gast') }] }),
  command({ t: 'marks', gebiet: 'a2', marks: [{ key: 'h:7', status: 'completed', op: stamp('gast') }] }),
  command({ t: 'run-end', id: 'l1' }),
] });
is((await until('the answers for the guest', () => of(phone.inbox, 'answers')[0])).answers.map((a) => a.verdict.t), ['accepted', 'rejected', 'rejected'], 'marks there, not elsewhere, and does not end it');
const before = stamp('gast');
const ending = Date.now();
is((await push(member, { t: 'run-end', id: 'l1' })).json.answers[0].verdict.t, 'accepted', 'the Lauf ends');
ok((await Promise.race([phone.closed.then(() => true), sleep(5000)])) === true, 'the guest is disconnected');
ok(of(phone.inbox, 'error').length > 0 && Date.now() - ending < 5000, `told why, within five seconds (${Date.now() - ending} ms)`);
is((await call('GET', `/v6/aktionen/${aktion}/snapshot`, { cookie: gast })).status, 403, 'nothing is left to see');
const late = await push(gast, { t: 'marks', gebiet: 'a1', marks: [{ key: 'h:8', status: 'completed', op: before }, { key: 'h:9', status: 'completed', op: stamp('gast') }] });
is([late.status, late.json.answers[0].verdict.refused.map((r) => [r.index, r.reason.code])], [200, [[1, 'run_ended']]], 'what was done before the end is still taken, what came after it is not');
is((await push(gast, { t: 'run-resume', id: 'l1' })).json.answers[0].verdict.t, 'rejected', 'and nothing else is');
is((await call('POST', '/v6/invites/redeem', { body: { code: link.json.code } })).status, 404, 'and the link is dead');

// 8. a report from the app, with the largest log there may be: D1 takes it, the Leitung reads it back whole, the member does not
const log = JSON.stringify({ events: Array(20_000).fill('"zwei"') }).slice(0, 200_000);
const report = (id, over = {}) => call('POST', '/v6/meldungen', { cookie: member, body: { id, aktion_id: aktion, art: 'fehler', text: 'Nordstadt geht nicht auf', version: 'Version 1', geraet: 'Chrome, Android', log, ...over } });
is((await report('m-e2e')).status, 201, 'a member reports a fault with its log');
is((await report('m-e2e')).status, 201, 'sent again after a lost answer');
is((await report('m-e2e-2', { log: `${log}x` })).status, 400, 'a larger log is refused');
is((await call('GET', `/v6/meldungen?aktion=${aktion}`, { cookie: member })).status, 403, 'the member does not read the reports');
const reports = (await call('GET', `/v6/meldungen?aktion=${aktion}`, { cookie: owner })).json.meldungen;
is(reports.map((m) => [m.id, m.done_at, 'log' in m]), [['m-e2e', null, false]], 'the owner sees it once, without its log');
ok((await call('GET', '/v6/meldungen/m-e2e', { cookie: owner })).json.log === log, 'and reads the log as it was sent');
ok((await call('PATCH', '/v6/meldungen/m-e2e', { cookie: owner, body: { done: true } })).json.meldung.done_at > 0, 'and ticks it off');

// 9. rights that end close the connections they let in
const people = (await call('GET', `/v6/aktionen/${aktion}/people`, { cookie: owner })).json.people;
const grant = people.find((p) => p.display_name === 'Mio').grant_id;
// one capability switched off: the open connection had the old rights, the next one has the new ones
const change = (options) => call('PATCH', `/v6/grants/${grant}`, { body: { minus: ['mark'] }, ...options });
is((await change({})).status, 401, 'nobody changes rights without signing in');
is((await change({ cookie: member })).status, 403, 'nor their own');
is((await change({ cookie: owner, body: { plus: ['everything'] } })).status, 400, 'nor to something that does not exist');
const asked = Date.now();
is((await change({ cookie: owner })).status, 200, 'the owner takes a capability away');
ok((await Promise.race([mio.closed.then(() => true), sleep(5000)])) === true, 'the member is asked to come back');
const back = socket(aktion, member);
await back.opened;
is((await until('the greeting', () => of(back.inbox, 'hello')[0])).you.access.grants[0].minus, ['mark'], 'and is told what they may do now');
ok(Date.now() - asked < 5000, `within five seconds (${Date.now() - asked} ms)`);
back.send({ t: 'commands', commands: [command({ t: 'marks', gebiet: 'a1', marks: [{ key: 'h:5', status: 'completed', op: stamp('mio') }] })] });
const verdict = (await until('the answer', () => of(back.inbox, 'answers')[0])).answers[0].verdict;
is([verdict.t, verdict.reason?.code], ['rejected', 'forbidden'], 'a mark is refused now');
is((await call('DELETE', `/v6/grants/${grant}`, { cookie: owner })).status, 200, 'the grant ends');
const closed = await Promise.race([back.closed, sleep(5000).then(() => 'still open')]);
ok(closed !== 'still open', 'the member is disconnected');
ok(of(back.inbox, 'error').length > 0, 'and told why');
ok(kim.ws.readyState === WebSocket.OPEN, 'the owner stays');
is((await call('GET', `/v6/aktionen/${aktion}/snapshot`, { cookie: member })).status, 404, 'and the way in is gone');

// a session that ends without the Aktion hearing of it (the message to it was lost): its connection ends all the same, because the Aktion asks the
// directory again. Seen to the end below, the time in between is used
const quiet = await call('POST', '/v6/session/password', { body: { handle: KIM, password: PASSWORD, label: 'Laptop' } });
const laptop = socket(aktion, quiet.cookie);
await laptop.opened;
laptop.send({ t: 'subscribe', since: null });
await until('the laptop hears the Aktion', () => of(laptop.inbox, 'presence')[0]);
const since = Date.now();
if (LOCAL) {
  const { id } = (await call('GET', '/v6/devices', { cookie: quiet.cookie })).json.devices.find((d) => d.current);
  sql(`UPDATE sessions SET revoked_at = ${since} WHERE id = '${id}'`);
  is((await call('GET', '/v6/me', { cookie: quiet.cookie })).status, 401, 'the session is over');
}

// once a day what is over is deleted, whether or not anybody signs in
if (LOCAL) {
  const old = Date.now() - 91 * 86_400_000;
  sql(`INSERT INTO meldungen (id, aktion_id, at, written_at, art, text, version, geraet) VALUES ('m-old', '${aktion}', ${old}, ${old}, 'fehler', 'x', 'x', 'x')`);
  is((await fetch(`${base}/cdn-cgi/handler/scheduled`)).status, 200, 'the clock rings');
  is(sql("SELECT count(*) AS n FROM meldungen WHERE id = 'm-old'")[0].n, 0, 'the old report is gone');
}

// only the right password opens the door. Against a real instance this shows that the platform's derivation works there, not only locally
for (const password of ['wrong horse battery', 'x', PASSWORD.toUpperCase()]) {
  const refused = await call('POST', '/v6/session/password', { body: { handle: KIM, password } });
  is([refused.status, refused.json.error.code, refused.cookie], [401, 'invalid_credentials', null], 'a wrong password is refused');
}

// signing one device out ends that device's connection and no other (the directory's kick rule, in the Durable Object)
const again = await call('POST', '/v6/session/password', { body: { handle: KIM, password: PASSWORD, label: 'Tablet' } });
is(again.status, 200, 'the owner signs in on a second device');
const tablet = socket(aktion, again.cookie);
await tablet.opened;
is((await call('POST', '/v6/session/logout', { body: {}, cookie: again.cookie })).status, 200, 'and signs that device out');
// ended by the server: its close frame arrived (CLOSING or CLOSED; the local proxy may hold the TCP end back), after the reason
await until('the server closes the tablet', () => tablet.ws.readyState >= WebSocket.CLOSING, 5000);
ok(of(tablet.inbox, 'error').length > 0, 'its connection ends, told why');
await sleep(500);
ok(kim.ws.readyState === WebSocket.OPEN, 'the first device stays connected');

// the map routes of 6 are gone from the edge: maps are pieces in KV (/v7/pieces)
for (const path of [`/v6/aktionen/${aktion}/gebiete/g1/map`, `/v6/maps/${'a'.repeat(32)}`]) {
  is((await call('GET', path, { cookie: owner })).status, 404, `${path} is gone`);
  is((await call('POST', path, { body: {}, cookie: owner })).status, 404, `POST ${path} is gone`);
}

// the app itself comes with the headers that keep it out of foreign frames, and names what may run in it
const app = await fetch(`${base}/`);
const page = await app.text();
is([app.headers.get('x-frame-options'), app.headers.get('content-security-policy'), app.headers.get('x-content-type-options')], ['DENY', "frame-ancestors 'none'", 'nosniff'], 'the headers of the app');
ok(/camera=\(self\), microphone=\(\)/.test(app.headers.get('permissions-policy')) && app.headers.get('strict-transport-security'), 'and what it may use of the device: the camera (for QR codes) by the app alone, no microphone');
const policy = /http-equiv="Content-Security-Policy" content="([^"]*)"/.exec(page)?.[1] ?? '';
ok(/script-src 'self' 'wasm-unsafe-eval' 'sha256-/.test(policy) && !policy.includes('__') && !/script-src[^;]*unsafe-inline/.test(policy), `only our own scripts run (${policy.slice(0, 120)})`);

// (somebody is at work: an Aktion that sleeps tells nobody anything, and asks when it wakes)
if (LOCAL) {
  const work = setInterval(() => kim.send({ t: 'presence', lauf: null }), 2000);
  await until('the connection of the ended session is closed', () => laptop.ws.readyState >= WebSocket.CLOSING, 75_000);
  clearInterval(work);
  ok(of(laptop.inbox, 'error').length > 0, `told why (after ${Math.round((Date.now() - since) / 1000)} s)`);
  await sleep(500);
  ok(kim.ws.readyState === WebSocket.OPEN, 'who is still signed in stays connected');
} else laptop.ws.close();

kim.ws.close();
console.log(`edge flow: ${checks} checks passed`);
