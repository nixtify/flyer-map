// PreToolUse hook for Bash: blocks what AGENTS.md forbids, so it does not depend on remembering it.
//   1. changing main (only pull requests do), referenz/* or a stable/* that exists already (a new one may be made), by git push or gh api;
//   2. wrangler (or the deploy script) aimed at production or an old instance: only flyer-map-8 and flyer-map-8-unstable may be touched.
// Exit 2 blocks the command; stderr is what Claude is told. It guards against slips, not against intent: a command hidden in a script or
// a variable passes. Tests: node --test '.claude/hooks/*.test.mjs'
import { execFileSync } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { basename, resolve } from 'node:path';
import { commands } from './shell-words.mjs';

// production and every old instance, version 7 included; this app may only use flyer-map-8 and flyer-map-8-unstable, each with -db/-pieces
const FORBIDDEN = (name) => name === 'flyer-map' || name === 'flyer-map-db' || /^flyer-map-(7(-|$)|unstable|beta|staging|admin-)/.test(name);

function block(why) {
  process.stderr.write(`Blockiert: ${why}\n`);
  process.exit(2);
}

let input;
try {
  input = JSON.parse(readFileSync(0, 'utf8'));
} catch {
  process.exit(0);
}
check(String(input?.tool_input?.command ?? ''), input?.cwd || process.cwd());

function check(line, start) {
  let dir = start;
  const switched = new Map(); // folder -> the branch an earlier command of this line went to (the hook runs before any of them)
  for (const [program, ...args] of commands(line)) {
    const name = basename(program);
    if (name === 'cd') dir = resolve(dir, (args.find((a) => !a.startsWith('-')) ?? '~').replace(/^~/, homedir()));
    else if (name === 'git') checkGit(args, dir, switched);
    else if (name === 'gh') checkGh(args, dir);
    else if (/^(ba|z)?sh$/.test(name) && args.some((a) => /^-\w*c$/.test(a))) check(args[args.findIndex((a) => /^-\w*c$/.test(a)) + 1] ?? '', dir);
    const script = /^(ba|z)?sh$/.test(name) ? basename(args.find((a) => !a.startsWith('-')) ?? '') : name;
    if (name === 'wrangler' || script === 'fm-edge-deploy.sh') checkWrangler(args, dir);
  }
}

function checkGit(args, start, switched) {
  let dir = start;
  let at = 0;
  for (; at < args.length && args[at].startsWith('-'); at++) {
    if (args[at] === '-C') dir = resolve(dir, args[++at] ?? '.');
    else if (/^(-c|--git-dir|--work-tree|--namespace)$/.test(args[at])) at++;
  }
  if (args[at] === 'switch' || args[at] === 'checkout') {
    const branch = goesTo(args.slice(at + 1), dir);
    if (branch !== null) switched.set(dir, branch);
  }
  if (args[at] !== 'push') return;
  const current = () => switched.get(dir) ?? currentBranch(dir);

  let remote = null;
  const plain = [];
  for (let i = at + 1; i < args.length; i++) {
    const a = args[i];
    if (/^--(all|branches|mirror)$/.test(a)) block('git push --all, --branches und --mirror nehmen geschützte Branches mit. Nur den eigenen Branch pushen (Skill pull-request).');
    if (a === '--repo') remote = args[++i];
    else if (a.startsWith('--repo=')) remote = a.slice(7);
    else if (/^(-o|--push-option|--receive-pack|--exec)$/.test(a)) i++;
    else if (!a.startsWith('-')) plain.push(a);
  }
  // with --repo git still takes the first plain word as the remote if there is one; looking at every word is the safe reading
  const refs = remote === null ? plain.slice(1) : plain;
  remote ??= plain[0] ?? 'origin';
  if (!refs.length && args.includes('--tags')) return; // tags alone
  for (const ref of refs.length ? refs : ['HEAD']) {
    const target = ref.replace(/^\+/, '').split(':').pop();
    if (target === '' || target.includes('*')) block('dieser Push trifft mehrere Branches auf einmal. Den eigenen Branch beim Namen nennen (Skill pull-request).');
    // a target worked out by the shell is nearly always the current branch
    protect(target === 'HEAD' || target === '@' || target.startsWith('$') ? current() : target, dir, remote);
  }
}

// the branch a switch or checkout ends on; null when it stays (checkout of files)
function goesTo(args, dir) {
  const made = args.findIndex((a) => /^(-c|-C|-b|-B|--create|--force-create|--orphan)$/.test(a));
  if (made >= 0) return args[made + 1] ?? null;
  if (args.includes('--')) return null;
  if (args.includes('--detach') || args.includes('-d')) return '';
  const name = args.find((a) => !a.startsWith('-'));
  const known = (ref) => {
    try {
      execFileSync('git', ['-C', dir, 'rev-parse', '--verify', '--quiet', ref], { stdio: 'ignore' });
      return true;
    } catch {
      return false;
    }
  };
  return name && (known(`refs/heads/${name}`) || known(`refs/remotes/origin/${name}`)) ? name : null;
}

// writing a ref through GitHub's API is a push by another way
function checkGh(args, dir) {
  if (args[0] !== 'api') return;
  const method = args.flatMap((a, i) => (a === '-X' || a === '--method' ? [args[i + 1]] : (/^(?:-X|--method=)(\w+)$/.exec(a)?.slice(1) ?? [])))[0]?.toUpperCase();
  for (const a of args) {
    const ref = /\/git\/refs\/heads\/([^?\s]+)/.exec(a)?.[1];
    if (ref && method && method !== 'GET') protect(decodeURIComponent(ref), dir, 'origin');
  }
}

function protect(target, dir, remote) {
  const branch = target.replace(/^(refs\/)?heads\//, '');
  if (branch === 'main') block('„main“ ändert sich nur per Pull Request (Skill pull-request).');
  if (branch.startsWith('referenz/')) block(`„${branch}“ ist eine Referenz und wird nie verändert.`);
  if (branch.startsWith('stable/') && onRemote(dir, remote, branch)) {
    block(`„${branch}“ ist eine Sicherung und wird nie überschrieben. Für einen neuen Stand die nächste Nummer nehmen (Skill pull-request §7).`);
  }
}

function currentBranch(dir) {
  try {
    return execFileSync('git', ['-C', dir, 'symbolic-ref', '--short', 'HEAD'], { encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] }).trim();
  } catch {
    return '';
  }
}

// a remote that cannot be asked counts as having the branch: better one push too few than a lost copy
function onRemote(dir, remote, branch) {
  try {
    return execFileSync('git', ['-C', dir, 'ls-remote', '--heads', remote, `refs/heads/${branch}`], { encoding: 'utf8', timeout: 20000, stdio: ['ignore', 'pipe', 'ignore'] }).trim() !== '';
  } catch {
    return true;
  }
}

function checkWrangler(args, dir) {
  for (const part of args.flatMap((a) => a.split(/[=,]/))) {
    if (FORBIDDEN(part)) block(`„${part}“ ist Produktion oder eine alte Instanz. Diese App läuft nur als flyer-map-8 und flyer-map-8-unstable (AGENTS.md).`);
  }
  // the config wrangler would read: the one named, else a wrangler file in the working directory
  const at = args.findIndex((a) => /^(-c|--config)(=|$)/.test(a));
  const named = at < 0 ? null : args[at].includes('=') ? args[at].slice(args[at].indexOf('=') + 1) : args[at + 1];
  const files = named ? [named] : ['wrangler.toml', 'wrangler.jsonc', 'wrangler.json'];
  const config = files.map((f) => resolve(dir, f)).find((f) => existsSync(f));
  if (!config) return;
  for (const match of readFileSync(config, 'utf8').matchAll(/"?(?:name|database_name|script_name)"?\s*[:=]\s*["']([^"']+)["']/g)) {
    if (FORBIDDEN(match[1])) block(`${config} nennt „${match[1]}“, das ist Produktion oder eine alte Instanz. Nur flyer-map-8 und flyer-map-8-unstable.`);
  }
}
