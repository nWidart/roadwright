import test from 'node:test';
import assert from 'node:assert/strict';
import { defaults, readKeys, actionFor, shortcutKey } from '../app/src/keys.ts';

test('each default reaches its own action', () => {
  for (const [action, key] of Object.entries(defaults)) {
    assert.equal(actionFor(defaults, shortcutKey({ key: key === 'Space' ? ' ' : key })), action);
  }
  assert.equal(shortcutKey({ key: 'r' }), 'R');
  assert.equal(shortcutKey({ key: '?', shiftKey: true }), '?');
});

test('leave browser commands, navigation, numbered choices and the console alone', () => {
  for (const key of ['Escape', 'Tab', 'ArrowUp', '1', '9', 'Enter', 'Dead', 'Shift', 'F5', '`']) {
    assert.equal(shortcutKey({ key }), undefined);
  }
  for (const modifier of ['altKey', 'metaKey', 'ctrlKey', 'isComposing']) {
    assert.equal(shortcutKey({ key: 'r', [modifier]: true }), undefined);
  }
  assert.equal(shortcutKey({ key: '²', code: 'Backquote' }), undefined);
});

test('restore reassigned keys together, leaving no alias for the old key', () => {
  const keys = readKeys('{"road":"Q","build":"R"}');
  assert.equal(actionFor(keys, 'Q'), 'road');
  assert.equal(actionFor(keys, 'R'), 'build');
  assert.equal(actionFor(keys, 'B'), undefined);
  assert.equal(keys.pause, 'Space');
  assert.equal(defaults.road, 'R');
});

test('bad or conflicting settings never take a shortcut away', () => {
  for (const saved of [null, 'bad', 'null', '[]', '{"road":"B"}', '{"road":"Escape"}', '{"road":1}', '{"road":"q","build":"Q"}']) {
    assert.deepEqual(readKeys(saved), defaults);
  }
});
