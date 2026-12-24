// Which version a way back leads to. node --test scripts/fm-edge-back.test.mjs
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { choose } from './fm-edge-back.mjs';

const version = (number, tag) => ({ id: `v${number}`, number, ...(tag && { annotations: { 'workers/tag': tag } }) });
const [A, B, C] = ['aaaaaaaaaaaa', 'bbbbbbbbbbbb', 'cccccccccccc'];
const back = (versions, live, wanted) => choose(versions, live, wanted).id;
// not in order; 3, 4 and 6 came from setting a secret
const versions = [version(2, B), version(5, C), version(1, A), version(3), version(6), version(4)];

test('without a commit: the newest version of the commit before, with the secrets of today', () => {
  assert.equal(back(versions, 'v5'), 'v4');
  assert.equal(back(versions, 'v6'), 'v4');
  assert.equal(back(versions, 'v4'), 'v1', 'not to the same code without its secrets');
});
test('a commit leads to its newest version, typed short or whole, also forward again', () => {
  assert.equal(back(versions, 'v5', B), 'v4');
  assert.equal(back(versions, 'v5', 'aaaaaaa'), 'v1');
  assert.equal(back(versions, 'v2', C + 'd'.repeat(28)), 'v6');
});
test('versions from before there were tags can be gone back to', () => {
  const old = [version(1), version(2), version(3, A)];
  assert.equal(back(old, 'v3'), 'v2');
  assert.equal(back(old, 'v2'), 'v1');
});
test('it stops where nothing sensible is left to do', () => {
  assert.throws(() => choose(versions, 'v1'), /nothing older/);
  assert.throws(() => choose(versions, 'v5', C), /live already/);
  assert.throws(() => choose(versions, 'v5', 'dddddddddddd'), /no version of.*known: cccccccccccc/);
  assert.throws(() => choose(versions, 'v5', 'v8.1'), /is no commit/);
  assert.throws(() => choose(versions, 'v9'), /not in the list/);
});
