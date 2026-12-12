import { saves as browserSaves } from './saves.mjs';
import { checkReference, checkReferenceWidth } from './reference-check.mjs';

// Check the card, mission search and rewards in the muted browser.
export async function checkDesktop({
  click,
  mouse,
  budget,
  send,
  evaluate,
  expect,
  shot,
  text,
  shown,
  key,
  speed,
  wait,
  until,
  reloads,
  port,
  press,
}) {
  const saves = (await import('node:child_process'))
    .execFileSync(process.execPath, ['tools/desktop-check.mjs', '--saves'], { encoding: 'utf8' })
    .trim()
    .split('\n');
  const loadSave = async (json) => {
    await reloads(() => send('Page.navigate', { url: `http://localhost:${port}/?seed=1` }));
    await browserSaves(send).clear();
    await evaluate(
      `localStorage.clear(); localStorage.setItem('roadwright-muted','1'); localStorage.setItem('roadwright.town', ${JSON.stringify(json)})`,
    );
    await reloads(() => send('Page.navigate', { url: `http://localhost:${port}/` }));
    expect((await text('#glance-people')).includes('15'), 'saved town opens');
  };
  expect(
    await evaluate('document.querySelectorAll(".m-dot.done").length === 0'),
    'empty level starts with pending objectives',
  );
  expect(
    (await text('#guide-action')).includes('street') && !(await shown('#deck-tray')),
    'first tip starts with a street',
  );
  await shot('first');
  await press('#stats-button');
  await evaluate("document.querySelector('#history-button').focus()");
  await key(' ', 'Space');
  expect(await shown('#town-history'), 'open history by keyboard');
  expect((await text('#town-history')).includes('No completed trips'), 'no trip estimate before arrivals');
  expect((await text('#town-history')).includes('No residents'), 'no happiness estimate before residents');
  await shot('history-empty');
  await key('Escape', 'Escape');
  expect(await evaluate('document.activeElement.id === "stats-button"'), 'closing history returns focus');
  await press('#guide-action');
  expect(await shown('#road-curve-bar'), 'guide picks the road tool');
  await shot('road');
  await press('#guide-close');
  expect(!(await shown('#guide')), 'dismiss guidance');
  await checkReference({ send, evaluate, expect, shot, until, press, key, shown });
  await press('#mission-toggle');
  expect(!(await shown('.m-list')), 'collapse missions');
  await press('#mission-toggle');
  await key('b', 'KeyB');
  expect(await shown('#deck-tray'), 'show deck for building');
  await shot('build');
  await key('F2', 'F2');
  expect(!(await shown('#tools')), 'watch with no UI');
  await key('Escape', 'Escape');
  expect(await shown('#tools'), 'restore UI');
  await key('r', 'KeyR');
  await click(90, 425);
  await click(460, 425);
  await key('Escape', 'Escape');
  await key('k', 'KeyK');
  expect(await evaluate(`document.querySelector('input[value="reshape"]').checked`), 'K selects Reshape');
  const before = await budget();
  await click(275, 425);
  await mouse('mouseMoved', { x: 670, y: 410 });
  await wait(200);
  await shot('reshape');
  await click(275, 540);
  await wait(350);
  expect((await budget()) < before, 'reshape spends money');
  await key('z', 'KeyZ', 2);
  await wait(350);
  expect((await budget()) === before, 'reshape undo');
  // The saved town's click targets below use a fixed desktop viewport.
  await send('Emulation.setDeviceMetricsOverride', { width: 1280, height: 773, deviceScaleFactor: 1, mobile: false });
  await loadSave(saves[0]);
  const tapAt = async (x, y) => {
    await mouse('mouseMoved', { x, y });
    await mouse('mousePressed', { x, y }, { buttons: 1 });
    await mouse('mouseReleased', { x, y });
    await wait(200);
  };
  await tapAt(487, 380);
  expect(await shown('#building-panel'), 'open a home for moving');
  await press('.bp-move');
  await mouse('mouseMoved', { x: 487, y: 315 });
  await wait(200);
  await shot('move');
  await key('Escape', 'Escape');
  expect(await shown('#building-panel'), 'cancel move and return');
  await press('.bp-move');
  await tapAt(487, 315);
  expect(await shown('#building-panel'), 'move and reopen home');
  await key('z', 'KeyZ', 2);
  await press('.bp-close');
  for (const layer of ['usage', 'noise', 'air', 'access', 'none']) {
    await press('#overlay-button');
    await press('input[value="' + layer + '"]');
    expect((await shown('#overlay-key')) === (layer !== 'none'), 'overlay ' + layer);
    if (layer === 'access') await shot('access');
  }
  await tapAt(1050, 345);
  expect((await text('#inspector-name')).includes('Road traffic'), 'inspect a road with Look');
  await shot('road-traffic');
  await key('Escape', 'Escape');
  await press('#stats-button');
  expect(
    !(await text('#milestone')).includes('of 2 people') && (await text('#milestone')).includes('Level 1'),
    'stats show level goals',
  );
  expect(
    (await text('#drives')).includes('deliveries') && (await text('#growth-sum')).includes('Targets'),
    'distinguish deliveries and level targets',
  );
  await shot('stats');
  expect(
    await evaluate(
      `(() => {const a=document.querySelector('#new-map'),r=a.getBoundingClientRect();return a.contains(document.elementFromPoint(r.left+r.width/2,r.top+r.height/2));})()`,
    ),
    'New map is clickable',
  );
  await evaluate(
    "document.querySelector('#ui-scale').value='1.1';document.querySelector('#ui-scale').dispatchEvent(new Event('change'))",
  );
  await press('#stats-button');
  await press('[aria-label="Show No route"]');
  expect(
    (await shown('#building-panel')) && (await text('#bp-needs')).includes('No route'),
    'mission finds a blocked building',
  );
  const widths = [1024, 1280, 1440];
  const resize = async width => {
    await send('Emulation.setDeviceMetricsOverride', {
      width,
      height: width === 1024 ? 768 : 850,
      deviceScaleFactor: 1,
      mobile: false,
    });
    await wait(350);
  };
  for (const width of widths) {
    await resize(width);
    await press('[aria-label="Show No route"]');
    await wait(100);
    await shot('panel-' + width);
    await checkReferenceWidth({ evaluate, expect, shot, press }, width);
    expect(
      await evaluate(
        `(() => {const a=document.querySelector('#mission-card').getBoundingClientRect(), b=document.querySelector('#building-panel').getBoundingClientRect();return a.right<b.left && b.right<=innerWidth && b.bottom<=innerHeight && b.top > document.querySelector('#map-actions').getBoundingClientRect().bottom})()`,
      ),
      'panel fits at ' + width,
    );
  }
  await press('.bp-tab:last-child');
  await press('.bp-person button');
  await press('#follow');
  expect(await evaluate("document.querySelector('#follow').ariaPressed === 'true'"), 'follow a named resident');
  await shot('resident');
  await press('#inspector-back');
  expect(await shown('#bp-people'), 'return to residents');
  // The westbound street has stranded workers. Keep the mission card visible.
  await press('#bp-close');
  for (const width of widths) {
    await resize(width);
    await press('#letters-button');
    await wait(350);
    const story = await text('#inspector-text');
    expect((await text('#letters-button')) === '1 letter' && story.includes('one-way') && story.includes('shop') &&
      story.includes('No road') && !story.includes('quick drives'), 'blocked trip letter at ' + width);
    expect(await evaluate(`(() => {
      const pin = document.querySelector('.letter-pin[aria-pressed=true]')?.getBoundingClientRect();
      const card = document.querySelector('#mission-card').getBoundingClientRect();
      const panel = document.querySelector('#inspector').getBoundingClientRect();
      return pin && pin.left > card.right && pin.right < panel.left && pin.top > 0 && pin.bottom < innerHeight
        && panel.right <= innerWidth && panel.bottom <= innerHeight;
    })()`), 'selected letter and pin fit at ' + width);
    await shot('story-' + width);
    await key('Escape', 'Escape');
  }
  await press('#stats-button');
  await press('#history-button');
  const range = await text('#town-history > strong');
  expect(range.includes('Day 6, 06:00') && !range.includes('Day 1,'), 'history starts with the reopened town');
  // The HUD normally updates every ten frames. No sample should look as
  // though it came from the future, even at the fastest test speed.
  await evaluate(`window.historyAhead = false;
    window.historyObserver = new MutationObserver(() => {
      const end = document.querySelector('#town-history > strong').textContent.split(' – ').at(-1);
      const now = document.querySelector('#clock-day').textContent + ', ' + document.querySelector('#clock-time').textContent;
      if (end > now) window.historyAhead = true;
    });
    window.historyObserver.observe(document.querySelector('#town-history'), { childList: true })`);
  await speed(8);
  expect(await until("document.querySelector('#town-history').textContent.includes('Day 7,')", 12000),
    'history advances through midnight at high speed');
  await press('#pause');
  const history = await text('#town-history');
  expect(await evaluate('window.historyObserver.disconnect(); !window.historyAhead'), 'town clock keeps up with readings');
  await wait(600);
  expect(history === (await text('#town-history')), 'town history stays still while paused');
  expect(await evaluate(`document.querySelectorAll('#town-history [role=img][aria-label] svg path').length === 4`),
    'each trend has a text alternative');
  expect(await evaluate("document.querySelector('#town-history .money path').getBBox().height > 0"),
    'the budget graph shows the change in money');
  for (const width of widths) {
    await resize(width);
    await shot('history-' + width);
    expect(await evaluate(`(() => {
      const panel = document.querySelector('#town-history');
      return panel.scrollWidth <= panel.clientWidth &&
        panel.getBoundingClientRect().bottom <= document.querySelector('#left').getBoundingClientRect().bottom;
    })()`), 'history fits at ' + width);
  }
  await press('#overview-button');
  expect(await shown('#new-map'), 'return from history to the town overview');
  for (const via of ['continue', 'escape']) {
    await loadSave(saves[1]);
    await speed(8);
    expect(await until("document.querySelector('#level-up-modal').open", 5000), 'level up opens');
    const before = await text('#clock');
    await wait(750);
    expect(before === (await text('#clock')), 'clock stops for reward');
    await shot('reward-' + via);
    if (via === 'continue') await press('#lu-continue');
    else {
      for (const type of ['keyDown', 'keyUp']) {
        await send('Input.dispatchKeyEvent', { type, key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27 });
      }
    }
    await until(
      `!document.querySelector('#level-up-modal').open && document.querySelector('#clock').textContent.trim().replace(/\\s+/g,' ') !== ${JSON.stringify(before)}`,
      2500,
    );
    expect(!(await shown('#level-up-modal')) && before !== (await text('#clock')), 'clock resumes after ' + via);
    expect(await evaluate('document.querySelector("input[name=speed]:checked").value==="8"'), 'speed retained');
  }
  // Reopen the real dialog while the player has already paused.
  await press('#pause');
  expect(await evaluate("document.querySelector('#pause').ariaPressed === 'true'"), 'manual pause');
  // The HUD samples the clock every ten frames. Let it display the final tick.
  await evaluate('window.desktopFrames = 0; requestAnimationFrame(function tick() { if (++window.desktopFrames < 12) requestAnimationFrame(tick); })');
  expect(await until('window.desktopFrames >= 12', 5000), 'clock updated after pausing');
  const frozen = await text('#clock');
  await evaluate("document.querySelector('#level-up-modal').showModal()");
  expect(await shown('#level-up-modal'), 'reopened reward while paused');
  await press('#lu-continue');
  await wait(750);
  expect(
    !(await shown('#level-up-modal')) &&
      (await evaluate("document.querySelector('#pause').ariaPressed === 'true'")) && frozen === (await text('#clock')),
    'closing a reward preserves manual pause',
  );
}
