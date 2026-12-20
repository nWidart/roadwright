import { test, expect } from './fixtures.mjs';
import { panels, roadGroup, buildLanes, populate } from './town.mjs';

test.describe.configure({ timeout: 120_000 });

test('Slip roads, yield signs and lane connections', { tag: '@town' }, async ({ page, game, map }) => {
  const { settle, shot, chips } = game;
  const { click, move, zoomAt } = map;
  const dotsApart = () =>
    page.evaluate(() => {
      const dots = [...document.querySelectorAll('#junction-panel .handle')].map(d => d.getBoundingClientRect());
      return dots.every((a, i) =>
        dots
          .slice(i + 1)
          .every(
            b =>
              Math.hypot(a.x + a.width / 2 - b.x - b.width / 2, a.y + a.height / 2 - b.y - b.height / 2) >=
              (a.width + b.width) / 2 - 1,
          ),
      );
    });

  await buildLanes(page, game, map);
  await page.locator('input[name="road-curve"][value="1"]').dispatchEvent('click');
  // An on-ramp: a one-way road drawn onto the junction where a one-way road
  // carries on, before and after it is built.
  await page.keyboard.press('KeyR');
  await page.keyboard.press('KeyR');
  await page.keyboard.press('Digit4');
  // Keep the test streets at their measured offsets from nearby guides.
  await move(330, 570);
  await click(330, 570, map.ALT);
  await click(420, 570);
  await click(510, 570);
  await page.keyboard.press('Escape');
  await zoomAt(421, 571, -300);
  await click(360, 590, map.ALT);
  await move(421, 571);
  await shot('lanes-3-on-ramp');
  await click(421, 571);
  await move(470, 620);
  await shot('lanes-4-on-ramp-built');

  // Slip roads: a one-way road drawn off the side of a street, out to the
  // right of its traffic, and one drawn onto it. The street gains a lane
  // beside each.
  /** Picks the first road of the group, two-way or one-way. */
  const firstRoad = async group => {
    await roadGroup(page, group);
    await page.keyboard.press('Digit4');
  };
  await firstRoad('Two-way');
  await click(395, 612, map.ALT);
  await click(520, 612);
  await page.keyboard.press('Escape');
  await firstRoad('One-way');
  await click(500, 613);
  await move(522, 630);
  const clearOfTools = await page.evaluate(
    () =>
      document.querySelector('#note').getBoundingClientRect().bottom <=
      document.querySelector('#dock').getBoundingClientRect().top,
  );
  expect.soft(clearOfTools, 'the slip road note stays above the help and the road tools').toBeTruthy();
  await shot('slip-1-off-preview');
  await click(522, 630);

  // The add lane tool, pointed from further back along the street into the
  // lane beside the slip road, would make that lane longer. Then the road
  // carries on from the end of the slip road, as it did.
  await page.keyboard.press('Quote');
  await click(410, 616);
  await move(490, 616);
  const extend = await chips();
  await shot('slip-1b-extend-preview');
  await page.keyboard.press('Escape');
  // Clicked first inside that lane and pointed back along the street, it
  // makes the lane longer too, from where the lane starts now.
  await click(496, 616);
  await move(430, 616);
  const fromInside = await chips();
  await shot('slip-1c-extend-from-inside-preview');
  await page.keyboard.press('Escape');
  await page.keyboard.press('Quote');
  await click(522, 630);
  expect
    .soft(
      extend.startsWith('[Extend lane'),
      'the add lane tool pointed into the lane beside a slip road makes that lane longer',
    )
    .toBeTruthy();
  expect
    .soft(
      fromInside.startsWith('[Extend lane'),
      'the add lane tool started inside the lane beside a slip road makes that lane longer',
    )
    .toBeTruthy();
  await click(400, 643, map.ALT);
  await move(440, 613);
  await shot('slip-2-on-preview');
  await click(440, 613);
  await move(470, 650);
  await shot('slip-3-built', 1500);
  // With the lane turned off, a slip road leaves straight from the kerb
  // lane: its preview says so, and the street keeps the lanes it had on
  // both sides of it.
  await page.keyboard.press('KeyL');
  await click(425, 611);
  await move(402, 598);
  expect.soft(await chips()).toContain('Slip road off, no lane');
  await click(402, 598);
  await page.keyboard.press('Escape');
  await firstRoad('Two-way');
  await page.keyboard.press('KeyU');
  for (const x of [410, 433]) {
    await move(x, 612);
    expect
      .soft(await chips(), 'a slip road drawn with the lane turned off leaves the road the lanes it had')
      .toMatch(/Already 1\+1 lanes/);
  }
  await page.keyboard.press('KeyU');
  await firstRoad('One-way');
  await page.keyboard.press('KeyL');
  await move(470, 650);
  await shot('slip-4-no-lane');
  // Off the far side, to the left of the traffic there, it is no slip road.
  await click(430, 611);
  await move(470, 596);
  await page.keyboard.press('Escape');
  // A flipped one-way road runs towards its first click: pulled out of the
  // side of a street and back against the traffic, it is a slip road on.
  await firstRoad('Two-way');
  await click(415, 525);
  await click(510, 525);
  await page.keyboard.press('Escape');
  await firstRoad('One-way');
  await page.keyboard.press('KeyL');
  await page.keyboard.press('KeyF');
  await expect(page.locator('#flip')).toHaveAttribute('aria-pressed', 'true');
  await click(465, 526);
  await move(435, 543);
  const flippedSlip = await chips();
  const oneWayHelp = await page.locator('#help').textContent();
  await shot('slip-5-flipped-preview');
  await click(435, 543);
  await page.keyboard.press('Escape');
  await move(470, 500);
  await shot('slip-6-flipped-built');
  expect
    .soft(
      flippedSlip.includes('Slip road on'),
      'F flips a one-way road: pulled out of a street and back, it is a slip road on',
    )
    .toBeTruthy();
  await expect(page.locator('#flip')).toHaveAttribute('aria-pressed', 'false');
  expect.soft(oneWayHelp, 'the help of a one-way road names the flip key and the slip lane key').toMatch(/F: .* L: /);
  // Joining an existing lane, the slip road gets a yield sign that
  // can be taken down, and restored by undo.
  await page.keyboard.press('KeyL');
  await page.keyboard.press('KeyJ');
  await page.keyboard.press('Digit4');
  await move(458, 528);
  const yieldAtMerge = await chips();
  expect
    .soft(yieldAtMerge.includes('Take down the yield sign'), 'the slip road joining the kerb lane has a yield sign')
    .toBeTruthy();
  await shot('slip-7-yield');
  await click(458, 528);
  expect.soft((await chips()).includes('Put up a yield sign'), 'the player can take down the slip road sign').toBeTruthy();
  await page.keyboard.press('Control+KeyZ');
  expect.soft((await chips()).includes('Take down the yield sign'), 'undo puts the slip road sign back').toBeTruthy();
  await zoomAt(421, 571, 300);
  await page.keyboard.press('KeyR');
  await page.keyboard.press('Digit4');
  await page.keyboard.press('KeyV');
  await page.locator('input[name="road-curve"][value="0"]').dispatchEvent('click');

  // The lanes panel at the T junction in the middle of the hamlet: every
  // connection through it. A lane in is picked with a click on its dot,
  // a way out of it cut with a click and put back with another.
  await page.keyboard.press('KeyJ');
  await page.keyboard.press('Digit1');
  await move(275, 470);
  await click(275, 470);
  await panels(page);
  expect.soft(await dotsApart(), 'no two dots of the lanes panel overlap').toBeTruthy();
  expect
    .soft(
      await page.evaluate(
        () =>
          document.querySelector('#junction-panel').getBoundingClientRect().bottom <
          document.querySelector('#help').getBoundingClientRect().top,
      ),
      'the junction panel stops above the help line',
    )
    .toBeTruthy();
  await shot('junction-1-panel');
  await page.locator('#junction-panel .handle').first().click();
  await shot('junction-1-picked');
  await page.locator('#junction-panel .way[aria-checked="true"] .ring').first().hover();
  await settle();
  await shot('junction-1-cut-hover');
  await page.locator('#junction-panel .way[aria-checked="true"] .ring').first().click();
  await page.locator('#junction-panel .way[aria-checked="false"] .ring').first().hover();
  await settle();
  await shot('junction-1-connect-hover');
  await page.locator('#junction-panel .way[aria-checked="false"] .ring').first().click();
  await page.locator('#junction-panel').getByText('Back to default', { exact: true }).click();

  // Esc lets go of the lane, then puts the panel away, then the tool.
  await page.keyboard.press('Escape');
  await page.keyboard.press('Escape');
  await panels(page);
  await page.keyboard.press('Escape');

  // The lanes panel where the slip road leaves the street: every lane in
  // and every connection can be told apart and clicked.
  await page.keyboard.press('KeyJ');
  await page.keyboard.press('Digit1');
  await click(500, 613);
  expect.soft(await dotsApart(), 'no two dots of the lanes panel overlap at a slip road').toBeTruthy();
  await shot('slip-3-lanes');
  await page.keyboard.press('Escape');
  await page.keyboard.press('Escape');
});

test('Traffic lights, signs and junction layouts', { tag: '@town' }, async ({ page, game, map }) => {
  const { settle, shot, chips, playFor } = game;
  const { click, move } = map;
  const pointer = page.mouse;

  await populate(page, game, map);
  await page.keyboard.press('KeyJ');
  await page.locator('#junction-items label:has(input[value="2"])').first().hover();
  await expect(page.locator('#tip')).toBeVisible();

  await page.keyboard.press('Digit2');
  await move(494, 380);
  await click(494, 380);
  await panels(page);
  await playFor(4, 3000);
  await expect(
    page
      .locator('#phases .phase-demand')
      .filter({ hasText: 'Peak' })
      .filter({ hasText: '% used' })
      .filter({ hasText: 'of cycle' })
      .first(),
  ).toBeVisible();
  await shot('junction-2-phases-worked-out');
  expect
    .soft(
      await page.evaluate(() => {
        const longer = document.querySelector('#phases .controls [aria-label^="Longer"]');
        const diagram = document.querySelector('#phases .phase svg');
        const seconds = () => parseInt(document.querySelector('#phases .controls output').textContent, 10);
        const before = seconds();
        longer.focus();
        longer.click();
        return seconds() === before + 2 && document.activeElement === longer && diagram.isConnected;
      }),
      'changing the green keeps the same focused button and drawing',
    )
    .toBeTruthy();
  // A lane given green in the first phase as well: a clash with the
  // traffic already going, which the card warns of.
  const phase = page.locator('#phases .phase').first();
  const red = phase.getByRole('button', { pressed: false }).first();
  const lane = await red.getAttribute('aria-label');
  expect(lane).toContain('from the');
  await red.focus();
  await page.keyboard.press('Enter');
  const green = phase.getByRole('button', { name: lane, exact: true });
  await expect(green).toBeFocused();
  await expect(green).toHaveAttribute('aria-pressed', 'true');
  await page.keyboard.press('Space');
  await expect(green).toHaveAttribute('aria-pressed', 'false');
  await green.click();
  await expect(green).toHaveAttribute('aria-pressed', 'true');
  await page.locator('#phases').getByText('+ Add phase', { exact: true }).click();
  await expect(page.locator('#phases .phase-demand').filter({ hasText: 'All red' }).first()).toBeVisible();
  await shot('junction-2-phases');
  await page.locator('#phases .warn:visible button').first().click();
  await page.evaluate(() => document.querySelector('#phases').close());
  await settle();
  await panels(page);
  // The lanes of the junction with lights, a lane picked.
  await page.keyboard.press('Digit1');
  await click(494, 380);
  await page.locator('#junction-panel .handle:nth-of-type(2)').first().click();
  await shot('junction-2-lanes-lit');
  await page.keyboard.press('Escape');
  await page.keyboard.press('Escape');
  await page.keyboard.press('Digit2');
  await page.locator('#inspector-close').dispatchEvent('click');
  await playFor(4, 4000);
  await map.closeUp(494, 380);
  await move(530, 440);
  await shot('junction-3-lights');
  await map.closeUp(494, 380, 600);
  // Find a spot where the preview offers the requested edit.
  const clickFirst = async (label, places, wanted) => {
    for (const [x, y] of places) {
      await move(x, y);
      const said = await chips();
      if (!said.startsWith('REFUSED') && said.includes(wanted)) {
        await click(x, y);

        return { point: [x, y], preview: said };
      }
    }

    throw new Error(`No suitable junction for ${label}`);
  };
  await page.keyboard.press('Digit3');
  await clickFirst(
    'stop',
    [
      [160, 500],
      [165, 497],
    ],
    'Put up',
  );
  await page.keyboard.press('Digit4');
  await clickFirst(
    'yield',
    [
      [120, 500],
      [120, 505],
      [125, 495],
      [145, 480],
      [148, 482],
      [150, 475],
      [135, 515],
    ],
    'Put up',
  );
  // Signs are undone one at a time, and done again.
  await page.keyboard.press('Control+KeyZ');
  await page.keyboard.press('Control+KeyY');
  await playFor(4, 4000);
  await map.closeUp(140, 500);
  await move(100, 470);
  await shot('junction-4-signs');
  await map.closeUp(140, 500, 600);
  // The main street marked as a priority road by hand, end to end: the
  // diamond shows where a road gives way to it. Taken off again with undo.
  await page.keyboard.press('Digit5');
  const { point: marked } = await clickFirst(
    'priority',
    [
      [210, 486],
      [205, 488],
      [215, 484],
      [200, 490],
    ],
    'Make it a priority road',
  );
  await map.closeUp(275, 470);
  await move(...marked);
  expect
    .soft((await chips()).includes('Take the priority road off'), 'the road marked shows as a priority road')
    .toBeTruthy();
  await shot('junction-4-priority-road');
  await map.closeUp(275, 470, 600);
  await page.keyboard.press('Control+KeyZ');
  await page.keyboard.press('KeyI');

  // Each size over the same junction: small, the usual one, two lanes.
  const ringsAcross = [];
  for (const ring of ['1', '3', '2']) {
    await page.keyboard.press(`Digit${ring}`);
    await move(494, 380);
    const said = await chips();

    ringsAcross[Number(ring)] = Number(/(\d+) m across/.exec(said)?.[1]);
    if (ring === '3') await shot('layout-two-lane-preview');
  }
  expect
    .soft(
      ringsAcross[1] < ringsAcross[2] && ringsAcross[2] < ringsAcross[3],
      'a small roundabout is smaller than the usual one, and one of two lanes larger',
    )
    .toBeTruthy();
  // Turn lanes over the same junction, and a T-junction on a road.
  await page.keyboard.press('Digit4');
  await move(494, 380);
  const turnLanes = await chips();
  expect.soft(turnLanes, 'turn lanes over a junction say how many').toMatch(/\d turn lanes?/);
  await shot('layout-turn-lanes-preview');
  await page.keyboard.press('Digit5');
  await move(333, 482);
  const tJunction = await chips();
  expect.soft(tJunction, 'a T-junction on a road says what it is').toMatch(/T-junction/);
  await shot('layout-t-junction-preview');
  await page.keyboard.press('Digit2');
  const { point: around, preview } = await clickFirst(
    'roundabout',
    [
      [494, 520],
      [494, 380],
      [275, 470],
    ],
    'Roundabout here',
  );
  await page.keyboard.press('KeyV');
  await playFor(8, 10000);
  await map.closeUp(...around);
  await shot('junction-5-roundabout');
  // The ring made of avenues, dragged round against its traffic: it stays
  // one-way, with two lanes, and its arrows all go round the same way.
  const radius = Number(/(\d+) m across/.exec(preview)?.[1] ?? 40) / 2;
  const ring = Array.from({ length: 80 }, (_, step) => {
    const angle = 0.3 + (1.9 * Math.PI * step) / 79;
    return [around[0] + radius * Math.cos(angle), around[1] + radius * Math.sin(angle)];
  });
  await roadGroup(page, 'Two-way');
  // U turns the upgrade mode on, or off if it is on already.
  const mode = page.locator('input[name="road-mode"]:checked');
  if ((await mode.inputValue()) !== 'upgrade') await page.keyboard.press('KeyU');
  await page.keyboard.press('Digit5');
  await map.hold(ring);
  expect.soft(await chips(), 'a ring made of avenues stays one-way').toMatch(/one-way, 1 lane → one-way, 2 lanes/);
  await shot('junction-6-ring-avenue-preview');
  await pointer.up();
  await page.keyboard.press('KeyV');
  await shot('junction-7-ring-avenue-built', 2000);
});
