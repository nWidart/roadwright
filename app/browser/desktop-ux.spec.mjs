import { test, expect } from './fixtures.mjs';

async function joined(group) {
  const edges = await group.evaluate(el => [...el.children].filter(child => child.offsetWidth).map(child => {
    const { left, right } = child.getBoundingClientRect();
    const style = getComputedStyle(child);
    return { left, right, start: parseFloat(style.borderTopLeftRadius), end: parseFloat(style.borderTopRightRadius) };
  }));
  expect(edges.length).toBeGreaterThan(1);
  expect(edges[0].start).toBeGreaterThan(0);
  expect(edges.at(-1).end).toBeGreaterThan(0);
  for (let i = 1; i < edges.length; i++) {
    expect(edges[i - 1].end).toBe(0);
    expect(edges[i].start).toBe(0);
    expect(edges[i - 1].right - edges[i].left).toBeCloseTo(1);
  }
}

test.describe('Desktop controls', { tag: '@desktop' }, () => {
  test('a valid street and home leave no refusal until another placement', async ({ game, page, map }) => {
    await map.frame();
    await page.locator('[aria-label="Show Drive to work across two blocks"]').click();
    await expect(page.locator('#overlay-title')).toContainText('Routes for needed trips');
    await page.locator('#overlay-off').click();
    await page.keyboard.press('r');
    await map.click(90, 425);
    await map.click(460, 425);
    await expect.poll(game.budget).toBeLessThan(3000);
    await game.rewritten();
    expect(await game.chips()).not.toContain('REFUSED');
    await expect(page.locator('#road-notes')).toBeHidden();
    await game.shot('street-complete');
    await page.keyboard.press('b');
    await map.click(200, 411);
    await expect(page.locator('#build-badge')).toHaveText('8');
    expect(await game.chips()).not.toContain('REFUSED');
    await map.click(200, 411);
    expect(await game.chips()).toContain('REFUSED');
    await map.click(300, 411);
    await page.locator('#undo').click();
    await expect(page.locator('#build-badge')).toHaveText('8');
    await page.keyboard.press('Space');
    await expect(page.locator('#pause')).toHaveAttribute('aria-pressed', 'true');
    await expect(page.locator('#build-badge')).toHaveText('8');
    await page.locator('#redo').click();
    await page.keyboard.press('Space');
    await expect(page.locator('#pause')).toHaveAttribute('aria-pressed', 'false');
    await page.locator('#undo').focus();
    await page.keyboard.press('Space');
    await expect(page.locator('#build-badge')).toHaveText('8');
    await page.locator('#reference-button').click();
    await page.keyboard.press('Escape');
    await page.keyboard.press('Space');
    await expect(page.locator('#reference')).toBeHidden();
    await expect(page.locator('#pause')).toHaveAttribute('aria-pressed', 'true');
  });

  test('keyboard cursor can build and inspect without the mouse', async ({ page, game }) => {
    const press = key => page.keyboard.press(key);
    const canvas = page.getByRole('application');
    await press('Tab');
    await expect(canvas).toBeFocused();
    await press('r');
    await press('Enter');
    for (let i = 0; i < 7; i++) await press('ArrowRight');
    await expect(page.locator('#note')).toContainText('$');
    await game.shot('keyboard-street');
    await press('Enter');
    await expect.poll(game.budget).toBeLessThan(3000);
    await press('Escape');
    await press('b');
    for (let i = 0; i < 3; i++) await press('ArrowLeft');
    await press('ArrowUp');
    await press('Enter');
    await expect(page.locator('#build-badge')).toHaveText('8');
    await press('v');
    await press('Enter');
    await expect(page.locator('#building-panel')).toBeVisible();
    await expect(page.locator('#building-panel')).toContainText('Building satisfaction');
    await expect(page.locator('.bp-score')).toHaveAttribute('data-mood', 'pending');
    await game.shot('keyboard-building');
    await joined(page.locator('.bp-tabs'));
    await page.getByRole('tab', { name: 'Needs' }).press('ArrowRight');
    await expect(page.locator('#bp-people')).toBeVisible();
    await expect(page.locator('.bp-tab[aria-selected=true]')).toBeFocused();
    await page.keyboard.press('Home');
    await expect(page.locator('#bp-needs')).toBeVisible();
  });

  test('the game bars share an outer border and highlight the active controls', async ({ page, game }) => {
    const ink = 'rgb(43, 51, 80)';
    const clear = 'rgba(0, 0, 0, 0)';
    for (const selector of ['#overlays', '#tools']) {
      const bar = page.locator(selector);
      await expect(bar).toHaveCSS('border-top-color', 'rgba(32, 44, 66, 0.44)');
      await expect(bar).toHaveCSS('border-top-width', '1px');
      for (const button of await bar.locator('button:not([aria-pressed=true])').all()) {
        await expect(button).toHaveCSS('border-top-color', clear);
      }
    }
    await expect(page.locator('#tools [role=separator]:visible')).toHaveCount(2);
    await game.shot('game-bars');
    const overlays = page.locator('#overlay-button');
    await overlays.click();
    await expect(overlays).toHaveCSS('border-top-color', ink);
    const road = page.locator('button[data-tool=road]');
    await road.click();
    await expect(page.locator('button[data-tool=look]')).toHaveCSS('border-top-color', clear);
    await expect(road).toHaveCSS('border-top-color', ink);
    await expect(road).toHaveCSS('background-color', 'rgb(255, 216, 77)');
    await expect(road).toHaveCSS('border-radius', '7px');
  });

  test('option buttons share an outline and Help explains goals and restores hints', async ({ page, game }) => {
    const outlined = async (selectors, color = 'rgb(199, 201, 198)') => {
      for (const selector of selectors.split(',')) {
        const button = page.locator(selector).first();
        await expect(button).toHaveCSS('border-top-style', 'solid');
        await expect(button).toHaveCSS('border-top-color', color);
        await expect(button).toHaveCSS('border-top-width', '1px');
      }
    };
    await outlined('#pause,#guide-action');
    await joined(page.locator('#time [role=radiogroup]'));
    await page.keyboard.press('r');
    await joined(page.locator('#road-groups'));
    await joined(page.locator('#road-options'));
    await page.locator('#guide-close').click();
    await page.locator('#reference-button').click();
    await page.locator('#reference-search').fill('two blocks');
    await expect(page.locator('#reference-results')).toContainText('junction');
    await page.locator('#hints').click();
    await expect(page.locator('#guide')).toBeVisible();
    await page.locator('#settings-button').click();
    await outlined('#keys-tab');
    await outlined('#general-tab,#settings-close,#sandbox-button', 'rgb(43, 51, 80)');
    await joined(page.locator('#settings [role=tablist]'));
    await game.shot('general');
    await page.locator('#keys-tab').click();
    await outlined('[data-bind=road],#reset-keys');
    await game.shot('bindings');
    await page.locator('#settings-close').click();
    await page.locator('#towns').click();
    await outlined('#town-export');
    await outlined('#town-save,#return-menu', 'rgb(43, 51, 80)');
    await expect(page.locator('#town-close')).toHaveCSS('border-top-color', 'rgba(0, 0, 0, 0)');
    await game.shot('town-menu');
  });

  test('short desktops keep the guide above the dock and the toolbar in one row', async ({ page, game }) => {
    await page.locator('#settings-button').click();
    await page.locator('#ui-scale').selectOption('1.1');
    await page.locator('#settings-close').click();
    await page.keyboard.press('r');
    for (const [width, height] of [[821, 640], [1024, 700], [1024, 717], [1024, 768], [1280, 717], [1440, 900]]) {
      await page.setViewportSize({ width, height });
      await game.settle();
      const bounds = selector => page.locator(selector).boundingBox();
      const clock = await bounds('#time');
      expect((await bounds('#map-actions')).x).toBeGreaterThan(clock.x + clock.width);
      const guide = await bounds('#guide');
      const left = await bounds('#left');
      expect(guide.y + guide.height).toBeLessThanOrEqual(left.y + left.height);
      expect(guide.y + guide.height).toBeLessThan((await bounds('#dock')).y);
      expect((await bounds('#redo')).y).toBeCloseTo((await bounds('button[data-tool=look]')).y);
      expect(await page.locator('#mission-card').evaluate(el => el.scrollWidth <= el.clientWidth + 1)).toBe(true);
      if (height === 768) await game.shot('short-desktop-guide');
    }
    // A small window starts with the goals folded. Opened, they scroll and
    // leave the guide where it can be read, even under a letter.
    const guide = page.locator('#guide');
    const last = page.locator('#mission-goals').getByRole('button', { name: 'Map tiles' });
    const goalsScroll = async (goal = last) => {
      await expect(guide).toBeInViewport({ ratio: 1 });
      await expect(goal).not.toBeInViewport();
      await goal.scrollIntoViewIfNeeded();
      await expect(goal).toBeInViewport({ ratio: 1 });
      await expect(guide).toBeInViewport({ ratio: 1 });
    };
    await page.setViewportSize({ width: 1024, height: 700 });
    await page.locator('#mission-toggle[aria-expanded=false]').click();
    await game.shot('short-desktop-goals-open');
    await goalsScroll();
    await page.setViewportSize({ width: 821, height: 640 });
    await page.locator('#mission-goals').evaluate(goals => { goals.scrollTop = 0; });
    await goalsScroll();
    await page.locator('#mission-goals').evaluate(goals => { goals.scrollTop = 0; });
    // The game hides the button again while no letter waits.
    await page.addStyleTag({ content: '#letters-button[hidden] { display: inline-flex !important }' });
    await page.locator('#letters-button').evaluate(letters => { letters.textContent = '1 letter'; });
    await game.shot('smallest-desktop-letter');
    // The list is down to one goal at a time.
    await goalsScroll(page.locator('#mission-goals .m-row').last());
  });

  test('the cards keep their width when the goals fold or the guide goes', async ({ page, game, map }) => {
    await map.frame();
    await page.keyboard.press('r');
    await map.click(90, 425);
    await map.click(460, 425);
    await page.keyboard.press('Escape');
    // Short words, which leave the cards room to shrink.
    const guide = page.locator('#guide');
    await expect(guide).toContainText('Place a home beside the street');
    const card = page.locator('#mission-card');
    const toggle = page.locator('#mission-toggle');
    const width = async box => {
      await game.settle();
      return (await box.boundingBox()).width;
    };
    await expect(toggle).toHaveAttribute('aria-expanded', 'true');
    const open = await width(card);
    expect(await width(guide)).toBe(open);
    await toggle.click();
    await game.shot('goals-folded');
    expect(await width(card)).toBe(open);
    expect(await width(guide)).toBe(open);
    // The map beside the cards still takes a click. Playwright refuses one
    // that something else would catch.
    const { x, y, width: across } = await guide.boundingBox();
    await page.getByRole('application').click({ position: { x: x + across + 20, y } });
    await page.keyboard.press('Escape');
    await page.locator('#guide-close').click();
    expect(await width(card)).toBe(open);
    await toggle.click();
    expect(await width(card)).toBe(open);
  });

  test('cards below the guide leave the goals and the guide where they are', async ({ page, game }) => {
    await page.setViewportSize({ width: 1280, height: 800 });
    await page.keyboard.press('r');
    const goals = page.locator('#mission-goals');
    const guide = page.locator('#guide');
    await expect(guide).toBeInViewport({ ratio: 1 });
    await game.settle();
    const before = [await goals.boundingBox(), await guide.boundingBox()];
    // Show the delays and the day's card as a busy town does at midnight.
    await page.evaluate(() => {
      document.head.append(Object.assign(document.createElement('style'), {
        textContent: ':is(#lost-time, #day-card)[hidden] { display: grid !important }',
      }));
      document.querySelector('#lost-time ol').innerHTML = [1, 2, 3].map(rank =>
        `<li><button type="button"><span class="lost-rank">${rank}</span>${5 - rank} cars held up</button></li>`).join('');
      document.querySelector('#day-title').textContent = 'Day 12 is done';
      document.querySelector('#day-card .went').textContent = '148 of 161 workers got in on time.';
    });
    await game.settle();
    await game.shot('cards-below-guide');
    expect([await goals.boundingBox(), await guide.boundingBox()]).toEqual(before);
    expect(await goals.evaluate(el => el.scrollHeight - el.clientHeight)).toBe(0);
    // The whole column scrolls to them.
    const lost = page.locator('#lost-time');
    await lost.getByRole('button').last().scrollIntoViewIfNeeded();
    await expect(lost.getByRole('button').last()).toBeInViewport({ ratio: 1 });
  });

  test('sandbox is offered with the maps and names its temporary save', async ({ page, game }) => {
    await page.goto('/');
    await page.locator('#new-game').click();
    await game.shot('new-game');
    await page.locator('#new-sandbox').click();
    await game.reloads(() => page.locator('#sandbox-dialog button[value=yes]').click());
    await expect(page.locator('#sandbox-label')).toBeVisible();
    await page.locator('#towns').click();
    await expect(page.locator('#return-menu')).toContainText('this tab');
  });
});

test('Space-drag pans mid-road without building or pausing', { tag: '@desktop' }, async ({ game, page, map }) => {
  await map.frame();
  await page.keyboard.press('r');
  await map.click(90, 425);
  await map.move(460, 425);
  await expect.poll(game.chips).toMatch(/\[\d+ m\]/);
  const preview = await game.chips();
  await game.shot('pan-start');

  const { x, y } = map.at(460, 425);
  await page.keyboard.down('Space');
  await page.mouse.down();
  await page.mouse.move(x + 160, y + 80, { steps: 12 });
  await page.keyboard.up('Space');
  await page.mouse.up();
  await expect(page.locator('#pause')).toHaveAttribute('aria-pressed', 'false');
  expect(await game.budget()).toBe(3000);
  // The endpoint should have followed the pointer by exactly the pan distance.
  await expect.poll(game.chips).toBe(preview);
  await game.shot('pan-end');
  await page.mouse.click(x + 160, y + 80);
  await expect.poll(game.budget).toBeLessThan(3000);
  await game.shot('pan-built');
});

test('Space pauses after leaving Help, Watch or a mouse-selected overlay', { tag: '@desktop' }, async ({ page, game }) => {
  const press = key => page.keyboard.press(key);
  const pause = page.locator('#pause');
  await press('Shift+Slash');
  await expect(page.locator('#reference')).toBeVisible();
  await press('Escape');
  await press('Space');
  await expect(pause).toHaveAttribute('aria-pressed', 'true');
  await press('F2');
  await press('Escape');
  await press('Space');
  await expect(pause).toHaveAttribute('aria-pressed', 'false');
  await page.locator('#overlay-button').click();
  await page.locator('#overlay-choices').getByText('Lane delay').click();
  await press('Escape');
  await press('Space');
  await expect(pause).toHaveAttribute('aria-pressed', 'true');
  await page.locator('#overlay-off').click();
  await press('Space');
  await expect(pause).toHaveAttribute('aria-pressed', 'false');
  await page.locator('#guide-close').click();
  await press('Space');
  await expect(pause).toHaveAttribute('aria-pressed', 'true');
});
