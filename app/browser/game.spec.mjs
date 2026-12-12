import { test, expect } from '@playwright/test';
import { openHamletPage } from '../../tools/browser.mjs';
import { checkInterchanges } from '../../tools/interchange-check.mjs';
import { checkTown } from '../../tools/town-check.mjs';
import { checkDesktop } from '../../tools/desktop-browser.mjs';
import { checkSandbox } from '../../tools/sandbox-browser.mjs';
import { checkSettings } from '../../tools/settings-browser.mjs';
import { checkScenarios } from '../../tools/scenario-browser.mjs';
import { checkLibrary } from '../../tools/library-check.mjs';
import { checkCard } from '../../tools/card-check.mjs';
import { checkLetters } from '../../tools/letters-check.mjs';
import { checkShortRoads } from '../../tools/short-roads-check.mjs';
import { checkBrush } from '../../tools/brush-check.mjs';

const PARTS = {
  town: checkTown,
  interchanges: (page) => checkTown(page, { check: checkInterchanges }),
  desktop: (page) => checkTown(page, { check: checkDesktop }),
  sandbox: (page) => checkTown(page, { check: checkSandbox }),
  library: checkLibrary,
  settings: checkSettings,
  scenarios: checkScenarios,
  card: checkCard,
  letters: checkLetters,
  short: checkShortRoads,
  brush: checkBrush,
};
// Report each broken rule at its call site and finish playing the scenario.
const checkRule = (holds, rule) => expect.soft(holds, rule).toBeTruthy();
const quick = process.env.ROADWRIGHT_MODE === 'quick';
for (const [part, check] of Object.entries(PARTS)) {
  test(part, async ({ page }, info) => {
    test.setTimeout(15 * 60_000);
    const dir = process.env.ROADWRIGHT_OUTPUT ?? info.outputDir;
    const game = await openHamletPage(page, process.env.ROADWRIGHT_SHOTS ? dir : null);
    try {
      await check({ ...game, dir, expect: checkRule }, { quick });
    } finally {
      expect.soft(game.problems).toEqual([]);
    }
  });
}
