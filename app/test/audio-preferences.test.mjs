import test from 'node:test';
import assert from 'node:assert/strict';

const defaults = { master: 80, music: 25, environment: 35, effects: 70, frequency: 'occasional' };

// Each import starts a fresh visit with its own cached settings.
function visit(t, storage) {
  Object.defineProperty(globalThis, 'localStorage', { configurable: true, value: storage });
  return import('../src/audio/preferences.ts?' + t.name);
}

test('read sound settings once and keep saved zeroes', async t => {
  const getItem = t.mock.fn(() => '{"music":0,"frequency":"off"}');
  const { audioPreferences } = await visit(t, { getItem });
  assert.deepEqual(audioPreferences(), { ...defaults, music: 0, frequency: 'off' });
  assert.strictEqual(audioPreferences(), audioPreferences());
  assert.equal(getItem.mock.callCount(), 1);
});

test('bound volumes and recover bad fields independently', async t => {
  const { audioPreferences } = await visit(t, {
    getItem: () => '{"master":101,"music":"50","environment":-2,"effects":17,"frequency":"often","mute":true}',
  });
  assert.deepEqual(audioPreferences(), { ...defaults, master: 100, environment: 0, effects: 17 });
});

test('replace corrupt settings and notify listeners with the saved mix', async t => {
  const writes = [];
  const storage = { getItem: () => '{', setItem: (key, json) => writes.push([key, JSON.parse(json)]) };
  const { audioPreferences, onAudioChange, setAudioPreferences } = await visit(t, storage);
  assert.deepEqual(audioPreferences(), defaults);
  const changes = [];
  onAudioChange(settings => changes.push(settings));
  setAudioPreferences({ effects: 0 });
  setAudioPreferences({ frequency: 'continuous' });
  const first = { ...defaults, effects: 0 };
  const last = { ...first, frequency: 'continuous' };
  assert.deepEqual(changes, [first, last]);
  assert.deepEqual(audioPreferences(), last);
  assert.deepEqual(writes, [['roadwright.audio', first], ['roadwright.audio', last]]);
});

test('changes still reach playback when storage is blocked', async t => {
  function blocked() { throw new Error('Storage unavailable'); }
  const { audioPreferences, onAudioChange, setAudioPreferences } = await visit(t, {
    getItem: blocked, setItem: blocked,
  });
  assert.deepEqual(audioPreferences(), defaults);
  let heard;
  onAudioChange(settings => { heard = settings; });
  setAudioPreferences({ master: 10, frequency: 'regular' });
  assert.deepEqual(heard, { ...defaults, master: 10, frequency: 'regular' });
  assert.deepEqual(audioPreferences(), heard);
});
