import assert from 'node:assert/strict';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { runnerImport } from 'vite';

const root = fileURLToPath(new URL('../', import.meta.url));
globalThis.window = { innerWidth: 800, innerHeight: 600, matchMedia: () => ({ matches: false }) };
const { module: { setupRoadNotes } } = await runnerImport('./src/map/road-notes.ts', { root, configFile: false });

test('regional view shows two clear labels and yields to construction, buildings and controls', () => {
  const labels = Array.from({ length: 5 }, () => ({ style: {}, offsetWidth: 40, offsetHeight: 20 }));
  const notes = { children: labels };
  globalThis.document = {
    querySelector: () => notes,
    querySelectorAll: () => [{ getBoundingClientRect: () => ({ left: 470, right: 530, top: 50, bottom: 100 }) }],
  };
  globalThis.DOMRect = class {
    constructor(x, y, w, h) { Object.assign(this, { left: x, right: x + w, top: y, bottom: y + h }); }
  };
  const map = { scale: { x: 0.3 }, toGlobal: p => p };
  const scene = { map, plotBounds: [{ left: 370, right: 430, top: 50, bottom: 100 }] };
  let generated = true;
  let preview = false;
  const sim = {
    generated_play: () => generated,
    new_roads: () => labels.flatMap((_, i) => [100 * (i + 1), 100, 1]),
    new_road_notes: () => labels.map((_, i) => String(i)),
  };
  const { showRoadNotes } = setupRoadNotes({ sim, scene, view: { groundBounds: b => b } },
    { hidden: true }, () => null, () => preview);
  showRoadNotes();
  assert.equal(notes.hidden, false);
  assert.deepEqual(labels.map(l => l.style.visibility), ['hidden', '', '', 'hidden', 'hidden']);
  preview = true;
  showRoadNotes();
  assert.equal(notes.hidden, true);
  generated = false;
  preview = false;
  showRoadNotes();
  assert.equal(notes.hidden, true);
  map.scale.x = 0.5;
  showRoadNotes();
  assert.equal(notes.hidden, false);
});
