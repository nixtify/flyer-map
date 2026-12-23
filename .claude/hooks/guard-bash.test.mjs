// What the guard stops and what it lets through, run as Claude Code runs it. node --test '.claude/hooks/*.test.mjs'
import assert from 'node:assert/strict';
import { execFileSync, spawnSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { after, test } from 'node:test';
import { fileURLToPath } from 'node:url';

const HOOK = fileURLToPath(new URL('./guard-bash.mjs', import.meta.url));
const root = mkdtempSync(join(tmpdir(), 'guard-'));
after(() => rmSync(root, { recursive: true, force: true }));
const git = (dir, ...args) => execFileSync('git', ['-C', dir, '-c', 'user.name=t', '-c', 'user.email=t@example.invalid', ...args], { stdio: 'ignore' });

// a remote that holds stable/v1, one clone on main and one on a branch of its own
const remote = join(root, 'remote');
mkdirSync(remote);
git(remote, 'init', '-b', 'main');
git(remote, 'commit', '--allow-empty', '-m', 'start');
git(remote, 'branch', 'stable/v1');
const [onMain, onBranch] = ['on-main', 'on-branch'].map((n) => join(root, n));
for (const dir of [onMain, onBranch]) execFileSync('git', ['clone', '-q', remote, dir], { stdio: 'ignore' });
git(onBranch, 'switch', '-c', 'ui/suche');
writeFileSync(join(root, 'old.jsonc'), '{ "name": "flyer-map" }');
mkdirSync(join(root, 'old'));
writeFileSync(join(root, 'old', 'wrangler.toml'), 'name = "flyer-map-beta"');

const runs = (command, cwd) => spawnSync('node', [HOOK], { input: JSON.stringify({ tool_input: { command }, cwd }), encoding: 'utf8' }).status;

const stopped = [
  'git push origin main', 'git push origin HEAD:main', 'git push origin +main', 'git push origin x:heads/main', 'git push origin x:refs/heads/main',
  'git push origin :main', 'git push origin --delete main', '(git push origin main)', '{ git push origin main; }', 'git push origin main&', 'git push \\\n origin main',
  'git push --repo origin main', 'git push --repo=origin main', 'git -c a.b=c push origin main', 'FOO=1 git push origin "main"', 'bash -c "git push origin main"',
  'timeout 60 git push origin main', 'timeout -k 5 60 git push origin main', 'env -u X git push origin main', 'git checkout main && git merge ui/suche && git push',
  'git switch main; git push origin HEAD', 'git push --all', 'git push --branches', 'git push --mirror', 'git push origin "refs/heads/*:refs/heads/*"', 'git push origin :',
  'git push origin referenz/v5', 'git push origin main:stable/v1', `cd ${onMain} && git push`, `git -C ${onMain} push`,
  'gh api -X PATCH repos/o/r/git/refs/heads/main -f sha=1', 'gh api --method=DELETE repos/o/r/git/refs/heads/referenz/v5',
  'wrangler deploy --name flyer-map', 'npx wrangler deploy --name=flyer-map-unstable', 'node_modules/.bin/wrangler d1 execute flyer-map-db', 'npx --yes wrangler deploy --name flyer-map',
  'wrangler deploy --name flyer-map-7', 'wrangler d1 execute flyer-map-7-db --remote', 'wrangler kv namespace delete --title=flyer-map-7-pieces',
  `wrangler deploy --config=${root}/old.jsonc`, `wrangler deploy -c ${root}/old.jsonc`, `cd ${root}/old && wrangler deploy`,
];
const passed = [
  'git push', 'git push -u origin ui/suche', 'git push origin HEAD', 'git push --force-with-lease origin ui/suche 2>&1 | tail -3', 'git push origin main:refs/heads/stable/v2',
  'git fetch origin main && git rebase origin/main', 'git commit -m "nie git push origin main; oder doch"', "cat > notiz <<'E'\ngit push origin main\nE",
  'gh api repos/o/r/git/refs/heads/main', 'gh api -X PUT repos/o/r/pulls/1/merge -f sha=1', 'gh api -X DELETE repos/o/r/git/refs/heads/ui/suche',
  'wrangler deploy --name flyer-map-8', 'wrangler d1 migrations apply flyer-map-8-db', 'grep -rn flyer-map-db docs', 'grep -n flyer-map-db scripts/fm-edge-deploy.sh', 'git checkout main -- README.md && git push',
];
for (const c of stopped) test(`stops: ${c}`, () => assert.equal(runs(c, onBranch), 2));
for (const c of passed) test(`lets through: ${c}`, () => assert.equal(runs(c, onBranch), 0));
for (const c of ['git push', 'git push origin', 'git push origin 2>&1 | tail', 'git push origin @', 'git push -u origin HEAD', 'git push -u origin "$(git branch --show-current)"', 'git checkout README.md && git push']) test(`on main, stops: ${c}`, () => assert.equal(runs(c, onMain), 2));
for (const c of ['git stash push', 'git status', 'git push --tags', 'git switch --no-track -c ui/neu origin/main && git push -u origin HEAD', 'git checkout -b ui/neu && git push', 'git switch --detach && git push origin HEAD:ui/neu']) test(`on main, lets through: ${c}`, () => assert.equal(runs(c, onMain), 0));
test('what is not a hook input passes', () => assert.equal(spawnSync('node', [HOOK], { input: 'x' }).status, 0));
