// The part of the browser check that looks at short roads: a link of a
// few metres from the end of a street into a roundabout, and a bend next
// to a junction made an avenue. Each is drawn with the mouse on the first
// hamlet, with free build on, and looked at close up.

import { openHamlet } from './hamlet.mjs';

/** Checks short roads, with the helpers of the browser check. */
export async function checkShortRoads({ send, evaluate, expect, shot, key, mouse, chips, wait, port }) {
  const { camera, tileX, tileY, move, click, zoomTo, tool, road } = await openHamlet({ send, evaluate, key, mouse, wait, port });

  // A crossroads of streets made a roundabout, with a ring 25 m from its
  // middle, and a street from the south-east that stops as near the ring
  // as it may, 7 m off. A road that long was too short before.
  const out = [Math.SQRT1_2, Math.SQRT1_2];
  const [cx, cy] = [tileX - 26 * out[0], tileY - 26 * out[1]];
  const away = (metres) => [cx + out[0] * metres, cy + out[1] * metres];
  const start = camera.zoom;
  await zoomTo(tileX, tileY, 2);
  await road([[cx - 50, cy], [cx + 50, cy]]);
  await road([[cx, cy - 50], [cx, cy + 50]]);
  await key('j', 'KeyJ');
  await move(cx, cy);
  if (!(await chips()).includes('Roundabout here')) await key('j', 'KeyJ');
  await move(cx, cy);
  console.log('roundabout:', await chips());
  await click(cx, cy);
  // Closer, the pointer reaches less far than the gap.
  await zoomTo(...away(36), 7);
  await road([away(45), away(32)]);
  if ((await tool()) !== 'road') await key('r', 'KeyR');
  await click(...away(32));
  await move(...away(25));
  const link = await chips();
  console.log('link      :', link);
  const metres = Number(link.match(/\[(\d+) m\]/)?.[1]);
  expect(!link.startsWith('REFUSED') && metres < 12, 'a road a few metres long into a roundabout can be built');
  await shot('short-1-link-preview');
  await click(...away(25));
  await key('Escape', 'Escape');
  await zoomTo(...away(36), 5);
  await move(...away(40));
  await shot('short-2-link-built');
  await zoomTo(tileX, tileY, start);

  // A street east that bends round to the south through a corner of 19 m,
  // with a street from the north joining it where the bend starts. The
  // bend made an avenue.
  const [bx, by] = [tileX + 120, tileY];
  await zoomTo(bx, by, 4);
  await road([[bx - 40, by], [bx, by]]);
  await road([[bx, by], [bx + 12.1, by + 12.1], [bx + 12.1, by + 25]]);
  await road([[bx, by - 40], [bx, by]]);
  await zoomTo(bx, by, 8);
  if ((await tool()) !== 'road') await key('r', 'KeyR');
  await key('u', 'KeyU');
  await key('2', 'Digit2');
  await move(bx + 8.6, by + 3.5);
  const wider = await chips();
  console.log('avenue    :', wider);
  expect(/1 road/.test(wider) && !wider.startsWith('REFUSED'), 'a bend of 19 m next to a junction can be made an avenue');
  await shot('short-3-avenue-preview');
  await click(bx + 8.6, by + 3.5);
  await move(bx + 30, by - 20);
  await shot('short-4-avenue-built');
}
