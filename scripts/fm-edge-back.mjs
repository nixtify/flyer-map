// Chooses an earlier version of the Worker NAME and makes it the live one (called by fm-edge-back.sh with the account and the token).
import { pathToFileURL } from 'node:url';

const UNKNOWN = 'an unknown commit';

/** Newest first, each with the commit it runs. Setting a secret makes a version without a tag: it runs the code of the one before it. */
function withCommits(versions) {
  let commit = null;
  return [...versions]
    .sort((a, b) => a.number - b.number)
    .map((v) => ({ ...v, commit: (commit = v.annotations?.['workers/tag'] ?? commit) }))
    .reverse();
}

/** The version to go back to: the newest of the commit `wanted` (7 digits or more), else the newest of the commit before the current. */
export function choose(versions, currentId, wanted) {
  const all = withCommits(versions);
  const current = all.find((v) => v.id === currentId);
  if (!current) throw new Error('the current version is not in the list');
  const known = `known: ${[...new Set(all.map((v) => v.commit).filter(Boolean))].join(', ') || 'none'}`;
  if (wanted) {
    if (!/^[0-9a-f]{7,40}$/.test(wanted)) throw new Error(`'${wanted}' is no commit; ${known}`);
    const found = all.find((v) => v.commit && (wanted.startsWith(v.commit) || v.commit.startsWith(wanted)));
    if (!found) throw new Error(`no version of ${wanted.slice(0, 12)}; ${known}`);
    if (found.commit === current.commit) throw new Error(`${found.commit} is live already`);
    return found;
  }
  // versions from before there were tags have no known commit: each of them counts as one of its own
  const before = all.find((v) => v.number < current.number && (v.commit === null || v.commit !== current.commit));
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
  await ask('deployments', { strategy: 'percentage', versions: [{ version_id: to.id, percentage: 100 }], annotations: { 'workers/message': `back to ${to.commit ?? UNKNOWN}` } });
  console.log(`${NAME}: back to ${to.commit ?? UNKNOWN} (version ${to.number}, ${to.metadata?.created_on ?? 'no date'})`);
}

if (import.meta.url === pathToFileURL(process.argv[1]).href) {
  main(process.argv[2]).catch((e) => { console.error(`stopped: ${e.message}`); process.exit(1); });
}
