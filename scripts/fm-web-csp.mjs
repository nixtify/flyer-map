// Puts the hashes of the scripts and styles that stand in dist-fm/index.html into its Content-Security-Policy: whatever else gets into the page
// does not run. Called by scripts/fm-web-build.sh.   node scripts/fm-web-csp.mjs <dist>/index.html
import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';

const [file] = process.argv.slice(2);
const html = readFileSync(file, 'utf8');
const hashes = (tag) => [...html.replace(/<!--[\s\S]*?-->/g, '').matchAll(new RegExp(`<${tag}(?![^>]*\\ssrc=)[^>]*>([\\s\\S]*?)</${tag}>`, 'g'))]
  .map(([, text]) => `'sha256-${createHash('sha256').update(text).digest('base64')}'`).join(' ');
const policy = /(<meta http-equiv="Content-Security-Policy"[^>]*>)/;
if (!policy.test(html)) throw new Error('index.html has no Content-Security-Policy');
writeFileSync(file, html.replace(policy, (meta) => meta.replace('__SCRIPTS__', hashes('script')).replace('__STYLES__', hashes('style'))));
