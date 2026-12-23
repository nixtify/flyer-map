// PreToolUse hook for Bash: blocks what AGENTS.md forbids, so it does not depend on remembering it.
//   1. git push to main (changes reach it only through pull requests), to referenz/* and to a stable/* that exists already (a new one may be made).
//   2. wrangler (or the deploy script) aimed at production or an old instance: only flyer-map-7 may be touched.
// Exit 2 blocks the command; stderr is what Claude is told. Anything this script cannot read is let through (exit 0).
import { execFileSync } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import { resolve } from 'node:path';

// production and every old instance; flyer-map-7 and its -db/-pieces are the only names this app may use
const FORBIDDEN = (name) =>
  name === 'flyer-map' || name === 'flyer-map-db' || /^flyer-map-(unstable|beta|staging|admin-)/.test(name);

function block(why) {
  process.stderr.write(`${why}\n`);
  process.exit(2);
}

let input;
try {
  input = JSON.parse(readFileSync(0, 'utf8'));
} catch {
  process.exit(0);
}
const command = String(input?.tool_input?.command ?? '');
const cwd = input?.cwd || process.cwd();

// one shell command at a time: split on ; && || | and new lines (good enough for the commands an agent writes)
for (const segment of command.split(/&&|\|\||;|\||\n/)) {
  const words = segment.trim().split(/\s+/).map((w) => w.replace(/^['"]|['"]$/g, ''));
  checkPush(words);
  checkWrangler(segment, words);
}
process.exit(0);

function checkPush(words) {
  const git = words.indexOf('git');
  if (git < 0) return;
  const push = words.indexOf('push', git);
  if (push < 0) return;
  // the directory git works in: -C <dir> before the subcommand
  let dir = cwd;
  for (let i = git + 1; i < push; i++) if (words[i] === '-C' && words[i + 1]) dir = resolve(cwd, words[i + 1]);
  const after = words.slice(push + 1);
  if (after.some((w) => w === '--all' || w === '--mirror')) block('Blockiert: git push --all/--mirror würde geschützte Branches mitnehmen. Nur den eigenen Branch pushen (Skill pull-request).');
  const plain = after.filter((w, i) => !w.startsWith('-') && !(i > 0 && /^(-o|--push-option|--repo|--receive-pack|--exec)$/.test(after[i - 1])));
  const refspecs = plain.slice(1);
  const current = () => {
    try {
      return execFileSync('git', ['-C', dir, 'rev-parse', '--abbrev-ref', 'HEAD'], { encoding: 'utf8' }).trim();
    } catch {
      return '';
    }
  };
  const targets = refspecs.length === 0 ? [current()] : refspecs.map((r) => (r.includes(':') ? r.split(':').pop() : r));
  for (let target of targets) {
    target = target.replace(/^\+/, '').replace(/^refs\/heads\//, '');
    if (target === 'HEAD') target = current();
    if (target === 'main') block('Blockiert: direkt auf „main“ pushen ist verboten. Änderungen kommen nur per Pull Request dorthin (Skill pull-request).');
    if (target.startsWith('referenz/')) block(`Blockiert: „${target}“ ist eine Referenz und wird nie verändert.`);
    if (target.startsWith('stable/') && onRemote(dir, plain[0] ?? 'origin', target)) {
      block(`Blockiert: „${target}“ ist eine Sicherung und wird nie überschrieben. Für einen neuen Stand die nächste Nummer nehmen (Skill pull-request §7).`);
    }
  }
}

// a remote that cannot be asked counts as having the branch: better one push too few than a lost copy
function onRemote(dir, remote, branch) {
  try {
    return execFileSync('git', ['-C', dir, 'ls-remote', '--heads', remote, `refs/heads/${branch}`], { encoding: 'utf8', timeout: 20000 }).trim() !== '';
  } catch {
    return true;
  }
}

function checkWrangler(segment, words) {
  if (!/wrangler|fm-edge-deploy/.test(segment)) return;
  // names given on the command line (also as --name=x or in a URL-free token)
  for (const word of words) {
    for (const part of word.split(/[=,]/)) {
      if (FORBIDDEN(part)) block(`Blockiert: „${part}“ ist Produktion oder eine alte Instanz. Diese App läuft nur als flyer-map-7 (AGENTS.md).`);
    }
  }
  // the config wrangler would read: -c/--config <file>, else a wrangler file in the working directory
  let config = null;
  const at = words.findIndex((w) => w === '-c' || w === '--config');
  if (at >= 0 && words[at + 1]) config = resolve(cwd, words[at + 1]);
  else config = ['wrangler.toml', 'wrangler.jsonc', 'wrangler.json'].map((f) => resolve(cwd, f)).find((f) => existsSync(f)) ?? null;
  if (!config || !existsSync(config)) return;
  const text = readFileSync(config, 'utf8');
  for (const match of text.matchAll(/(?:name|database_name|script_name)\s*[:=]\s*"([^"]+)"/g)) {
    if (FORBIDDEN(match[1])) block(`Blockiert: ${config} nennt „${match[1]}“, das ist Produktion oder eine alte Instanz. Nur flyer-map-7.`);
  }
}
