import test from 'node:test';
import assert from 'node:assert/strict';
import { defaults, readKeys, actionFor, shortcutKey } from '../src/keys.ts';

test('each default reaches its own action', () => {
  for (const [action, key] of Object.entries(defaults)) {
    assert.equal(actionFor(defaults, shortcutKey({
      key: key === 'Space' ? ' ' : key.split('+').at(-1),
      code: key, ctrlKey: key.startsWith('Mod+'), shiftKey: key.includes('Shift+'),
    })), action);
  }
  assert.equal(shortcutKey({ key: 'r' }), 'R');
  assert.equal(shortcutKey({ key: '?', shiftKey: true }), '?');
});

test('ignore browser navigation, composing text and unsupported keys', () => {
  for (const key of ['Tab', 'Dead', 'Control', 'Meta', 'F5']) {
    assert.equal(shortcutKey({ key }), undefined);
  }
  for (const modifier of ['altKey', 'isComposing']) {
    assert.equal(shortcutKey({ key: 'r', [modifier]: true }), undefined);
  }
  assert.equal(shortcutKey({ key: '²', code: 'Backquote' }), 'Backquote');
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

test('turns have two editable key pairs and E is free of road tools', () => {
  assert.equal(defaults.turnLeft, 'Q');
  assert.equal(defaults.turnRight, 'E');
  assert.equal(actionFor(defaults, 'Z'), undefined);
  assert.equal(actionFor(defaults, 'Mod+Z'), 'undo');
  assert.equal(defaults.turnLeftAlt, ',');
  assert.equal(defaults.turnRightAlt, '.');
  const keys = readKeys(JSON.stringify({...defaults, turnLeft: 'F4', pick1: 'F9', undo: 'Mod+U'}));
  assert.equal(keys.turnLeft,'F4');
  assert.equal(keys.pick1,'F9');
  assert.equal(keys.undo,'Mod+U');
});

test('adding option 10 on 0 keeps a player who already uses 0', () => {
  assert.equal(defaults.pick10, '0');
  const { pick10, ...saved } = defaults;
  saved.pick1 = pick10;
  const keys = readKeys(JSON.stringify(saved));
  assert.equal(keys.pick1, '0');
  assert.notEqual(keys.pick10, '0');
  assert.equal(actionFor(keys, keys.pick10), 'pick10');
  assert.equal(readKeys(JSON.stringify({ road: 'Q' })).pick10, '0');
});

test('legacy custom keys survive the new camera defaults', () => {
  const keys = readKeys(JSON.stringify({road:'Q', watch:'Z', turnLeft:',', turnRight:'.', addlane:'E'}));
  assert.equal(keys.road,'Q');
  assert.equal(keys.watch,'Z');
  assert.equal(keys.turnLeft,',');
  assert.equal(keys.turnRight,'E');
  assert.equal(new Set(Object.values(keys)).size,Object.keys(defaults).length);
});

test('adding the bus lane key preserves existing custom bindings', () => {
  const { buslane, ...saved } = defaults;
  saved.addlane = 'Z';
  assert.equal(readKeys(JSON.stringify(saved)).addlane, defaults.addlane);
  saved.watch = defaults.addlane;
  const remapped = readKeys(JSON.stringify(saved));
  assert.equal(remapped.watch, defaults.addlane);
  assert.equal(remapped.addlane, 'Z');
  saved.road = buslane;
  const keys = readKeys(JSON.stringify(saved));
  assert.equal(keys.road, buslane);
  assert.notEqual(keys.buslane, buslane);
  assert.equal(actionFor(keys, keys.buslane), 'buslane');
});
