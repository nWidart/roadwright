import { test, expect } from './fixtures.mjs';

test(
  'town borders, markets and nested districts can be drawn and edited without changing roads',
  { tag: '@town' },
  async ({ game, page }) => {
    await game.commandOnce('playtest 5');
    await page.getByRole('button', { name: 'Start playtest' }).click();
    await page.locator('#stats-button').click();
    const launch = page.getByRole('button', { name: 'Towns & districts' });
    await launch.click({ timeout: 3000 });
    const dialog = page.getByRole('dialog', { name: 'Towns & districts' });
    const clock = page.locator('#clock-time');
    const at = await clock.textContent();
    const press = (name) => dialog.getByRole('button', { name, exact: true }).click();
    const paint = async (x, y, toX, toY) => {
      await page.mouse.move(x, y);
      await page.mouse.down();
      await page.mouse.move(toX, toY, { steps: 8 });
      await page.mouse.up();
    };
    await game.shot('areas-empty');
    await press('New town');
    await expect(dialog.getByRole('button', { name: 'Save town' })).toBeDisabled();
    await paint(345, 132, 345, 562);
    await dialog.getByLabel('Name', { exact: true }).fill('Westfield');
    await dialog.getByLabel('Speciality').selectOption('1');
    await press('Erase');
    await paint(345, 132, 345, 562);
    await press('Undo stroke');
    await press('Save town');
    await expect(dialog).toContainText('Food market');
    await press('New town');
    await press('Small');
    await paint(345, 210, 345, 510);
    await expect(dialog.getByRole('button', { name: 'Save town' })).toBeDisabled();
    await press('Box');
    await paint(430, 85, 805, 645);
    await dialog.getByLabel('Name', { exact: true }).fill('Eastbank');
    await press('Save town');
    await press('New district');
    await press('Small');
    await paint(579, 230, 591, 425);
    await dialog.getByLabel('Name', { exact: true }).fill('Old Quarter');
    await game.shot('areas-draw');
    await press('Save district');
    await expect(dialog).toContainText('Old Quarter');
    await expect(clock).toHaveText(at);
    await press('Close towns and districts');
    await expect(launch).toBeFocused();
    await game.reloads(() => page.reload());
    await page.locator('#stats-button').click();
    await launch.click();
    await expect(dialog).toContainText('Old Quarter');
    await dialog.getByLabel('Selected area').selectOption({ label: 'Eastbank' });
    for (const width of [1440, 1280, 1024, 390, 320]) {
      await page.setViewportSize({ width, height: width < 400 ? 844 : 768 });
      await game.settle();
      expect(await dialog.evaluate((el) => el.scrollWidth <= el.clientWidth + 1)).toBe(true);
      await game.shot('areas-' + width);
    }
    await press('Edit');
    await press('Remove');
    await press('Cancel');
    await expect(dialog).toContainText('Old Quarter');
    await press('Edit');
    await press('Remove');
    await press('Remove area');
    await expect(dialog).not.toContainText('Old Quarter');
    await expect(dialog).toContainText('Westfield');
  },
);

test('paint and erase a box in 3D while zoomed out, then cancel an edit', { tag: '@town' }, async ({ game, page }) => {
  await game.commandOnce('playtest 25');
  await game.reloads(() => page.getByRole('button', { name: 'Start playtest' }).click());
  await page.locator('#view-mode').click();
  await expect(page.locator('#view-mode')).toHaveAttribute('aria-pressed', 'true');
  await page.locator('#stats-button').click();
  await page.locator('#open-areas').click();
  const dialog = page.locator('#areas');
  const press = (name) => dialog.getByRole('button', { name, exact: true }).click();
  await press('New town');
  await press('Zoom out');
  await press('Box');
  async function box(capture = false) {
    await page.mouse.move(438, 185);
    await page.mouse.down();
    await page.mouse.move(410, 395, { steps: 5 });
    await expect(dialog).toContainText(/\d+ × \d+ m/);
    if (capture) await game.shot('areas-sizing-3d');
    await page.mouse.up();
    await expect(dialog).toContainText('Drag a box');
  }
  await box(true);
  await dialog.getByLabel('Name', { exact: true }).fill('Millwater');
  await expect(dialog.locator('.ui-metrics b').first()).toHaveText(/^[1-9][0-9]+$/);
  await game.shot('areas-box-3d');
  await press('Erase');
  await box();
  await expect(dialog.getByRole('button', { name: 'Save town' })).toBeDisabled();
  await press('Undo stroke');
  await press('Save town');
  await press('Edit');
  await press('Large');
  await page.mouse.move(430, 325);
  await page.mouse.down();
  await page.mouse.move(630, 414, { steps: 5 });
  await page.mouse.up();
  await expect(dialog.getByRole('button', { name: 'Undo stroke' })).toBeEnabled();
  await game.shot('areas-brush-3d');
  await page.keyboard.press('Escape');
  await expect(dialog.getByLabel('Selected area')).toContainText('Millwater');
  await page.keyboard.press('Escape');
  await expect(dialog).toBeHidden();
  await expect(page.locator('#view-mode')).toHaveAttribute('aria-pressed', 'true');
});
