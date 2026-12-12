import assert from 'node:assert/strict';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { runnerImport } from 'vite';

const root = fileURLToPath(new URL('../', import.meta.url));
const { module: theme } = await runnerImport('./src/theme.ts', { root, configFile: false });
const { module: roads } = await runnerImport('./src/map/roads.ts', { root, configFile: false });

test('the five road colours survive the round trip through single-precision speeds', () => {
  const limits = [30, 50, 70, 90, 120];
  const colours = limits.map(speed => theme.roadColour(Math.fround(speed / 3.6)));
  assert.deepEqual(colours, [0xfbf7ec, 0xffe9a8, 0xefbb78, 0xb3b0a4, 0x69778f]);
  assert.equal(theme.roadColour(14), colours[1]); // Older avenues.
});

test('motorway markings use light paint while other lanes keep their ink', () => {
  for (const [speed, color] of [[90, theme.INK], [120, theme.PAPER]]) {
    const strokes = [], fills = [];
    const layer = {
      moveTo() {}, lineTo() {}, poly() {},
      stroke(style) { strokes.push(style.color); },
      fill(style) { fills.push(style.color); },
    };
    // Two lanes of arrows, a divider and an edge line.
    const lines = [4, 4, 2, 6].flatMap((kind, y) => [2, kind, speed / 3.6, 0, y, 100, y]);
    roads.drawMarkings(layer, new Float32Array(lines), 3.5);
    assert.deepEqual(strokes, [color, color]);
    assert.deepEqual(fills, [color]);
  }
});

test('the wider outline only shows when the town is small on screen', () => {
  assert.equal(roads.outlineAlpha(0.3), 1);
  assert.ok(roads.outlineAlpha(0.75) > 0 && roads.outlineAlpha(0.75) < 1);
  assert.equal(roads.outlineAlpha(1), 0);
  assert.equal(roads.outlineAlpha(3), 0);
});
