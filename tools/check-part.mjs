// Runs one part of the browser check in a Chrome of its own, and hands the
// problems it found to `browser-check.mjs`, which runs the parts.
//
//   node tools/check-part.mjs <part> <folder> [quick] [shots]
import { mkdirSync } from 'node:fs';
import { openBrowser } from './browser.mjs';
import { checkInterchanges } from './interchange-check.mjs';
import { checkTown } from './town-check.mjs';
import { checkDesktop } from './desktop-browser.mjs';
import { checkSandbox } from './sandbox-browser.mjs';
import { checkSettings } from './settings-browser.mjs';
import { checkScenarios } from './scenario-browser.mjs';
import { checkLibrary } from './library-check.mjs';
import { checkCard } from './card-check.mjs';
import { checkLetters } from './letters-check.mjs';
import { checkShortRoads } from './short-roads-check.mjs';
import { checkBrush } from './brush-check.mjs';

const PARTS = {
  town: checkTown,
  interchanges: (page) => checkTown(page, { check: checkInterchanges }),
  desktop: (page) => checkTown(page, { check: checkDesktop }),
  sandbox: (page) => checkTown(page, { check: checkSandbox }),
  library: (page) => checkLibrary({ ...page, dir }),
  settings: checkSettings,
  scenarios: checkScenarios,
  card: checkCard,
  letters: checkLetters,
  short: checkShortRoads,
  brush: checkBrush,
};
const [part, dir, ...words] = process.argv.slice(2);
const shots = words.includes('shots') ? dir : null;
mkdirSync(dir, { recursive: true });
const page = await openBrowser({ dir: `${dir}/chrome-${part}`, debugPort: process.env.DEBUG_PORT, shots });
const { problems } = page;
try {
  await PARTS[part](page, { quick: words.includes('quick') });
} catch (error) {
  problems.push(`the ${part} part stopped: ${error.stack}`);
} finally {
  page.close();
}
process.send(problems, () => process.exit());
