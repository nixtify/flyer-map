// Writes dist-fm/sw.js from fm/crates/fm-app/web-sw/sw.js: the files of the build with the SHA-256 of each, and a hash over all of it, the headers and the
// worker itself as the name of its cache (a new build never writes into the old one's). Called by scripts/fm-web-build.sh last.   node scripts/fm-web-sw.mjs <dist> <template>
import { createHash } from 'node:crypto';
import { readFileSync, readdirSync, statSync, writeFileSync } from 'node:fs';
import { join, relative } from 'node:path';

// _headers is for Cloudflare: no browser can load it, but other headers are another build
const [dir, template] = process.argv.slice(2);
const files = [];
(function walk(d) {
  for (const name of readdirSync(d).sort()) {
    const path = join(d, name);
    if (statSync(path).isDirectory()) walk(path);
    else if (name !== 'sw.js' && name !== '_headers') files.push(relative(dir, path).split('\\').join('/'));
  }
})(dir);
const sha = (bytes) => createHash('sha256').update(bytes).digest('hex');
const worker = readFileSync(template, 'utf8').replace('__FILES__', JSON.stringify(Object.fromEntries(files.map((f) => [f, sha(readFileSync(join(dir, f)))]))));
const build = sha(worker + readFileSync(join(dir, '_headers'), 'utf8')).slice(0, 12);
writeFileSync(join(dir, 'sw.js'), worker.replace('__BUILD__', build));
console.log(`sw.js: build ${build}, ${files.length} files`);
