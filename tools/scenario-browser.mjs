// Run with the muted browser check's "scenarios" option.
export async function checkScenarios({ send, evaluate, expect, shot, text, shown, key, mouse, wait, until, reloads, press, speed, port }) {
  const base = `http://localhost:${port}/`;
  const escape = async () => {
    for (const type of ['keyDown', 'keyUp']) {
      await send('Input.dispatchKeyEvent', { type, key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27 });
    }
  };
  const street = async (width, zoom, points) => {
    await press('#guide-action');
    for (const [dx, dy] of points) {
      // The camera leaves 350 px for the cards and 70 and 150 above and below.
      const point = { x: (width + 350) / 2 + dx * zoom, y: 344 + dy * zoom };
      await mouse('mouseMoved', point);
      await mouse('mousePressed', point, { buttons: 1 });
      await mouse('mouseReleased', point);
    }
    await escape();
  };
  for (const [width, name, goal] of [
    [1024, 'river', 'across the river'],
    [1280, 'freight', 'deliveries'],
    [1440, 'peak', 'on time today'],
  ]) {
    await send('Emulation.setDeviceMetricsOverride', { width, height: 768, deviceScaleFactor: 1, mobile: false });
    await wait(300);
    expect(await shown('#scenario-button'), 'scenarios visible at ' + width);
    await press('#scenario-button');
    // The clock text normally trails the simulation by up to ten frames.
    await wait(450);
    const before = await text('#clock-time');
    await key('r', 'KeyR');
    await wait(1200);
    expect((await text('#clock-time')) === before, 'picker pauses at ' + width);
    expect(!(await shown('#road-curve-bar')), 'picker owns keys at ' + width);
    await shot('picker-' + width);
    await escape();
    expect(!(await shown('#scenarios')), 'Escape closes the picker');
    await press('#scenario-button');
    await reloads(() => press(`#scenarios a[href="?scenario=${name}"]`));
    expect((await text('#mission-card')).includes(goal), 'shows goal for ' + name);
    expect(await evaluate(`document.querySelector('#map-link').search === '?scenario=${name}'`), 'replay link');
    await shot(name + '-' + width);
    if (name === 'freight') {
      await street(width, (768 - 70 - 150) / (320 + 200), [[-95, -110], [275, -110]]);
      expect(await until('!document.querySelector("#keep-this").hidden', 3000), 'editing another scenario preserves the saved town');
      continue;
    }
    if (name !== 'river') continue;
    await street(width, (768 - 70 - 150) / (260 + 200), [[-120, 0], [120, 0]]);
    expect(await until("location.search === ''", 3000), 'first road keeps a new town');
    await speed(8);
    expect(await until('document.querySelector("#level-up-modal").open', 30000), 'river crossing completes');
    await shot('river-complete');
    expect((await text('#level-up-modal .lu-kicker')).includes('River crossing'), 'names the completed challenge');
    await press('#lu-continue');
    await evaluate("window.dispatchEvent(new Event('pagehide'))");
    await reloads(() => send('Page.reload'));
    expect((await text('#map-link')) === 'River crossing' && (await text('#mission-card')).includes('Level 2'), 'resumes a completed scenario');
  }
  await reloads(() => send('Page.navigate', { url: base + '?scenario=unknown' }));
  expect((await text('#map-link')) === 'River crossing' && (await text('#mission-card')).includes('Level 2'), 'other starts leave the kept scenario alone');
  const enterOrLeave = async () => {
    await press('#sandbox-button');
    await reloads(() => press('#sandbox-dialog button[value="yes"]'));
  };
  await enterOrLeave();
  expect((await text('#map-link')) === 'River crossing' && !(await shown('#mission-card')) &&
    (await text('#glance-budget')) === 'Free build', 'sandbox keeps the scenario map without its goals');
  await enterOrLeave();
  expect((await text('#map-link')) === 'River crossing' && (await text('#mission-card')).includes('Level 2'),
    'leaving the sandbox restores the completed scenario');
  await reloads(() => send('Page.navigate', { url: base + '?seed=42' }));
  expect((await text('#map-link')) === 'Map 42' && (await text('#mission-card')).includes('across two blocks'), 'ordinary maps still work');
}
