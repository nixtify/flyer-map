// Code of others that runs in GitHub Actions is named by its full commit: a tag can be moved to something else afterwards.
// To take a newer version: read what changed, then write its commit and, behind it, its tag (git ls-remote --tags https://github.com/<action>).
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

const github = fileURLToPath(new URL('../.github', import.meta.url));
/** What is wrong with a line of a workflow, or null. */
const wrong = (line) => {
  const used = /^\s*(?:-\s+)?["']?uses["']?\s*:\s*(.*)$/.exec(line)?.[1];
  if (used === undefined || /^["']?\.\//.test(used)) return null;
  return /^[\w.-]+\/[\w./-]+@[0-9a-f]{40} # v\d+\.\d+\.\d+$/.test(used) ? null : used;
};

test('actions of others are named by their commit', () => {
  const files = readdirSync(github, { recursive: true }).filter((f) => /\.ya?ml$/.test(f));
  const lines = files.flatMap((f) => readFileSync(`${github}/${f}`, 'utf8').split('\n').map((line, i) => [`${f}:${i + 1}`, line]));
  assert.ok(lines.filter(([, line]) => /uses:/.test(line)).length > 20, 'the workflows are read');
  assert.deepEqual(lines.filter(([, line]) => wrong(line)).map(([at, line]) => `${at} ${line.trim()}`), []);
});

test('a tag, a branch, a short commit and an image are refused, our own actions are not', () => {
  const commit = 'a'.repeat(40);
  for (const bad of ['a/b@v4', 'a/b@main', 'a/b@abc1234 # v1.0.0', `a/b@${commit}`, 'docker://alpine:3', '"a/b@v4"', 'a/b']) assert.ok(wrong(`      - uses: ${bad}`), bad);
  for (const good of [`a/b@${commit} # v4.4.0`, `a/b/c@${commit} # v4.4.0`, './.github/actions/rust-bau']) assert.equal(wrong(`      - uses: ${good}`), null, good);
});
