// Which version a way back leads to. node --test scripts/fm-edge-back.test.mjs
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { choose } from './fm-edge-back.mjs';

const version = (number, tag) => ({ id: `v${number}`, number, ...(tag && { annotations: { 'workers/tag': tag } }) });
const [A, B, C] = ['aaaaaaaaaaaa', 'bbbbbbbbbbbb', 'cccccccccccc'];
// not in order; 3 and 5 came from setting a secret
const versions = [version(2, B), version(6, C), version(1, A), version(3), version(4, C), version(5)];

test('without a commit: the last other one that was deployed', () => {
  assert.equal(choose(versions, 'v6').id, 'v2');
  assert.equal(choose(versions, 'v2').id, 'v1');
});
test('a commit leads to its newest version, typed short or whole', () => {
  assert.equal(choose(versions, 'v2', C + 'd'.repeat(28)).id, 'v6');
  assert.equal(choose(versions, 'v6', 'aaaaaaa').id, 'v1');
});
test('it stops where nothing sensible is left to do', () => {
  assert.throws(() => choose(versions, 'v1'), /nothing older/);
  assert.throws(() => choose(versions, 'v6', C), /live already/);
  assert.throws(() => choose(versions, 'v6', 'dddddddddddd'), /no version of.*known: cccccccccccc/);
  assert.throws(() => choose(versions, 'v6', 'v8.1'), /is no commit/);
  assert.throws(() => choose(versions, 'v9'), /not in the list/);
});
