// The part of the browser check that looks at the bulldozer's brush: a
// street cut by a dab of the small brush, a metre of road between two cuts
// taken in one dab, and a stroke of the large brush across a crossroads.
// Each is drawn with the mouse on the first hamlet, with free build on,
// and looked at close up.

import { openHamlet } from './hamlet.mjs';

/** Checks the brush, with the helpers of the browser check. */
export async function checkBrush({ send, evaluate, expect, shot, key, mouse, chips, wait, port }) {
  const { tileX, tileY, at, move, click, zoomTo, road } = await openHamlet({ send, evaluate, key, mouse, wait, port });
  /** Drags through `points` with the main button held. `look` is called
   *  before the button lifts. */
  const drag = async (points, look) => {
    await move(...points[0]);
    await mouse('mousePressed', at(...points[0]), { buttons: 1 });
    for (const [x, y] of points.slice(1)) {
      await mouse('mouseMoved', at(x, y), { buttons: 1 });
      await wait(60);
    }
    await look?.();
    await mouse('mouseReleased', at(...points.at(-1)));
    await wait(300);
  };
  /** Whether the brush in hand finds road under it at a place. */
  const roadUnder = async (x, y) => {
    await move(x, y);
    return /Remove/.test(await chips());
  };
  const caption = () => evaluate(`document.querySelector('#caption').textContent`);

  // A street east to west, and one north to south that crosses it, short
  // enough to stay clear of the panels at the bottom.
  const [cx, cy] = [tileX, tileY];
  await zoomTo(cx, cy, 3);
  await road([[cx - 60, cy], [cx + 60, cy]]);
  await road([[cx, cy - 30], [cx, cy + 30]]);

  // The bulldozer, then its small brush: 1 picks the whole piece, 2 and 3
  // the brushes, and X again steps through them.
  await key('x', 'KeyX');
  expect((await caption()).startsWith('Piece'), 'the bulldozer starts taking whole pieces');
  await key('x', 'KeyX');
  console.log('brush     :', await caption());
  expect((await caption()).startsWith('Small brush'), 'X again picks the small brush');

  // A dab half way along the west arm: 12 m of road goes.
  await zoomTo(cx - 30, cy, 12);
  await move(cx - 30, cy);
  const dab = await chips();
  console.log('dab       :', dab);
  expect(/Remove 12 m of road/.test(dab), 'a dab of the small brush takes 12 m of road');
  await shot('brush-1-dab-preview');
  await click(cx - 30, cy);
  expect(!(await roadUnder(cx - 30, cy)), 'the dab cut the street');
  // A second dab 13 m on leaves a metre of road between the two.
  await click(cx - 17, cy);
  await move(cx - 23.5, cy);
  const metre = await chips();
  console.log('metre     :', metre);
  expect(/Remove 1 m of road/.test(metre), 'a metre of road is left between two dabs, and one dab takes it');
  await shot('brush-2-metre-preview');
  await click(cx - 23.5, cy);
  expect(!(await roadUnder(cx - 23.5, cy)), 'the metre of road is gone');
  await move(cx - 20, cy - 10);
  await shot('brush-3-metre-gone');

  // The large brush, dragged across the crossroads from north-west to
  // south-east, looked at before it lifts.
  await key('3', 'Digit3');
  expect((await caption()).startsWith('Large brush'), '3 picks the large brush');
  await zoomTo(cx, cy, 6);
  const stroke = Array.from({ length: 11 }, (_, at) => [cx - 15 + 3 * at, cy - 15 + 3 * at]);
  await drag(stroke, async () => {
    const painted = await chips();
    console.log('stroke    :', painted);
    expect(/Remove \d+ m of road/.test(painted), 'a stroke shows the road it takes');
    await shot('brush-4-stroke-preview');
  });
  expect(!(await roadUnder(cx, cy)), 'the stroke took the crossroads');
  expect(await roadUnder(cx + 40, cy), 'the rest of the street stays');
  await move(cx + 30, cy - 30);
  await shot('brush-5-stroke-done');

  // Undo brings the crossroads back, as one change.
  await key('z', 'KeyZ', 2);
  await wait(300);
  expect(await roadUnder(cx, cy), 'undo brings the stroke back at once');
  await shot('brush-6-undone');
  await key('Escape', 'Escape');
}
