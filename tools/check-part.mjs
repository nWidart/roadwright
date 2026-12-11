// Runs one part of the browser check in a Chrome of its own, and hands the
// problems it found to `browser-check.mjs`, which runs the parts.
//
//   node tools/check-part.mjs <part> <folder> [quick] [shots]
import { mkdirSync } from 'node:fs';
import { openBrowser } from './browser.mjs';
import { checkTown } from './town-check.mjs';
import { checkCard } from './card-check.mjs';
import { checkLetters } from './letters-check.mjs';
import { checkShortRoads } from './short-roads-check.mjs';
import { checkBrush } from './brush-check.mjs';

const PARTS = {
  town: checkTown,
  desktop: (page) => checkTown(page, { desktop: true }),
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
