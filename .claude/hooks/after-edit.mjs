// PostToolUse hook for Edit/Write/MultiEdit on Rust files:
//   1. rustfmt the file (the workspace's rustfmt.toml and toolchain are found from the file's folder);
//   2. say so when the file grew past 300 lines (docs/MANIFEST-TECHNIK.md §3: one concept per file, 300 soft, 500 hard).
// Exit 2 shows stderr to Claude (the edit has happened already, nothing is undone). Anything that fails here is ignored: the real check is
// scripts/rs-check.sh.
import { execFileSync } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import { dirname, relative } from 'node:path';

let input;
try {
  input = JSON.parse(readFileSync(0, 'utf8'));
} catch {
  process.exit(0);
}
const file = input?.tool_input?.file_path;
if (!file || !file.endsWith('.rs') || !existsSync(file) || file.includes('/target/') || file.includes('/tests/vectors/')) process.exit(0);

// the pinned toolchain first; where rustup cannot fetch it (a cloud sandbox), the installed stable one
for (const env of [process.env, { ...process.env, RUSTUP_TOOLCHAIN: 'stable' }]) {
  try {
    execFileSync('rustfmt', ['--edition', '2021', file], { cwd: dirname(file), env, stdio: 'ignore', timeout: 20000 });
    break;
  } catch {
    // not formattable right now (half-written code) or no such toolchain: rs-check will say
  }
}

const lines = (text) => (text.endsWith('\n') ? text.split('\n').length - 1 : text.split('\n').length);
const now = lines(readFileSync(file, 'utf8'));
if (now <= 300) process.exit(0);

// only when it grew: files that were long already are named in docs/FEATURES.md and split on their own
let before = 0;
try {
  const root = execFileSync('git', ['rev-parse', '--show-toplevel'], { cwd: dirname(file), encoding: 'utf8' }).trim();
  before = lines(execFileSync('git', ['show', `HEAD:${relative(root, file)}`], { cwd: root, encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] }));
} catch {
  before = 0;
}
if (now <= before) process.exit(0);

const hard = now > 500 ? ' Über 500 bricht scripts/rs-check.sh ab.' : '';
process.stderr.write(`${file} hat jetzt ${now} Zeilen (vorher ${before}), mehr als 300. Nach Begriffen teilen (docs/MANIFEST-TECHNIK.md §3).${hard}\n`);
process.exit(2);
