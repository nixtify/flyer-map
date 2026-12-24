// Chooses an earlier version of the Worker NAME and makes it the live one (called by fm-edge-back.sh with the account and the token).
import { pathToFileURL } from 'node:url';

const tagOf = (version) => version?.annotations?.['workers/tag'];

/** The version to go back to: of the commit `wanted` (12 digits or more), else the newest deployed one older than the current. */
export function choose(versions, currentId, wanted) {
  const sorted = [...versions].sort((a, b) => b.number - a.number);
  const current = sorted.find((v) => v.id === currentId);
  if (!current) throw new Error('the current version is not in the list');
  const known = `known: ${sorted.map(tagOf).filter(Boolean).join(', ') || 'none'}`;
  if (wanted) {
    if (!/^[0-9a-f]{7,40}$/.test(wanted)) throw new Error(`'${wanted}' is no commit; ${known}`);
    const found = sorted.find((v) => tagOf(v) && (wanted.startsWith(tagOf(v)) || tagOf(v).startsWith(wanted)));
    if (!found) throw new Error(`no version of ${wanted.slice(0, 12)}; ${known}`);
    if (tagOf(found) === tagOf(current)) throw new Error(`${tagOf(found)} is live already`);
    return found;
  }
  // a secret that was set makes a version too: the same commit, or none
  const before = sorted.find((v) => v.number < current.number && tagOf(v) && tagOf(v) !== tagOf(current));
  if (!before) throw new Error(`nothing older than the current version; ${known}`);
  return before;
}

async function main(wanted) {
  const { API, NAME, CLOUDFLARE_ACCOUNT_ID, CLOUDFLARE_API_TOKEN } = process.env;
  const ask = async (path, body) => {
    const init = { headers: { authorization: `Bearer ${CLOUDFLARE_API_TOKEN}`, 'content-type': 'application/json' }, ...(body && { method: 'POST', body: JSON.stringify(body) }) };
    const answer = await (await fetch(`${API}/accounts/${CLOUDFLARE_ACCOUNT_ID}/workers/scripts/${NAME}/${path}`, init)).json();
    if (!answer.success) throw new Error(`Cloudflare refuses ${path}: ${answer.errors?.map((e) => `${e.code} ${e.message}`).join('; ')}`);
    return answer.result;
  };
  const [{ items }, { deployments }] = [await ask('versions?deployable=true'), await ask('deployments')];
  const to = choose(items, deployments[0].versions[0].version_id, wanted);
  // without ?force=true Cloudflare itself refuses a version whose secrets or Durable Object classes are not those of today
  await ask('deployments', { strategy: 'percentage', versions: [{ version_id: to.id, percentage: 100 }], annotations: { 'workers/message': `back to ${tagOf(to)}` } });
  console.log(`${NAME}: back to ${tagOf(to)} (version ${to.number}, ${to.metadata?.created_on ?? 'no date'})`);
}

if (import.meta.url === pathToFileURL(process.argv[1]).href) {
  main(process.argv[2]).catch((e) => { console.error(`stopped: ${e.message}`); process.exit(1); });
}
