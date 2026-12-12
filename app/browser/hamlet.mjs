// Draw close-up roads on the first tile with all tools unlocked.
export async function freeHamlet(page, game, map) {
  const { camera, click, zoomAt, width, height, TILE } = map;
  // Cards above the middle of the map can lower the top of the fitted view.
  const top = await page.locator('#top .card').evaluateAll(cards => cards
    .map(card => card.getBoundingClientRect())
    .filter(box => box.width > 0 && box.left <= innerWidth / 2 && box.right >= innerWidth / 2)
    .reduce((top, box) => Math.max(top, box.bottom), 70));
  const room = Math.max(120, height - top - 150);
  camera.zoom = Math.min(width, room) / (2 * TILE.size * 0.42 + 200);
  camera.x = width / 2 - camera.zoom * TILE.x;
  camera.y = top + room / 2 - camera.zoom * TILE.y;

  const zoomTo = (x, y, zoom) => zoomAt(x, y, -Math.log(zoom / camera.zoom) / 0.0015);
  const road = async points => {
    if (await game.toolInHand() !== 'road') await page.keyboard.press('KeyR');
    for (const point of points) await click(...point);
    // Joining another road can end the stroke on its own.
    if ((await page.locator('#help').textContent()).includes('carry on')) await page.keyboard.press('Escape');
  };
  await game.commandOnce('free on');
  await game.commandOnce('unlock');
  return { zoomTo, road };
}
