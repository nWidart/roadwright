// The part of the browser check that times the day's card: it stands
// still while the game is paused, goes by itself after a while, and the
// next day's card takes the place of one that the pointer holds up. It
// waits out the 15 s that a card stays, so it runs alongside the town check.

/** Checks how long the day's card stays, with the helpers of `browser.mjs`. */
export async function checkCard({ browserPage, evaluate, until, wait, expect, text, shown, press, hover, pointer, playUntil, nextCard, reloads }) {
  // A new hamlet, as the main part starts with.
  await evaluate('localStorage.clear()');
  await reloads(() => browserPage.reload());
  /** A place on the map, away from the card. */
  const middle = { x: 640, y: 330 };

  // The card's time stands still while the game is paused. Left alone
  // with the game running, it goes after a while: 15 s, in `pay.ts`.
  await nextCard();
  await pointer.move(middle.x, middle.y);
  await press('#pause');
  // Nothing tells that a time has not run out: the card has to be seen to
  // stay for longer than its 15 s.
  await wait(16000);
  console.log('paused    :', (await shown('#day-card')) ? 'card stays' : 'card gone');
  expect(await shown('#day-card'), 'the card stays while the game is paused');
  await press('#pause');
  await until(`document.querySelector('#day-card').getClientRects().length === 0`, 20000);
  console.log('left alone:', (await shown('#day-card')) ? 'card stays' : 'card gone');
  expect(!(await shown('#day-card')), 'the card goes by itself after a while');

  // A card held up by the pointer over it until the next midnight: the new
  // day's card takes its place.
  await nextCard();
  const first = await text('#day-title');
  const firstTitle = await evaluate(`document.querySelector('#day-title').textContent`);
  await hover('#day-card');
  await playUntil(`document.querySelector('#day-title').textContent !== ${JSON.stringify(firstTitle)}`, 60000);
  console.log('next day  :', first, '->', await text('#day-title'));
  expect((await shown('#day-card')) && (await text('#day-title')) !== first, 'the next day takes the place of a card still up');
}
