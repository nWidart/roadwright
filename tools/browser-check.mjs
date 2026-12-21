// Run the requested parts with Playwright Test. Each gets fresh browser storage.
import { spawnSync } from 'node:child_process';
import { mkdirSync } from 'node:fs';
import { resolve } from 'node:path';
import { createRequire } from 'node:module';

const ALONE = ['landscape', 'town', 'desktop', 'library', 'settings', 'scenarios', 'sandbox', 'letters', 'card', 'short', 'brush', 'interchanges', 'site'];
const [dir, ...words] = process.argv.slice(2);
const only = words.find((word) => word !== 'shots');
if (!dir || words.some((word) => ![...ALONE, 'quick', 'shots'].includes(word))) {
  console.error(`usage: node tools/browser-check.mjs <folder> [quick|${ALONE.join('|')}] [shots]`);
  process.exit(2);
}
const parts = ALONE.includes(only) ? [only]
  : only === 'quick' ? ['town', 'short', 'brush']
  : ['town', 'card', 'letters', 'short', 'brush', 'interchanges'];

mkdirSync(dir, { recursive: true });
const app = createRequire(new URL('../app/package.json', import.meta.url));
const result = spawnSync(process.execPath, [
  app.resolve('@playwright/test/cli'), 'test', '--grep', `@(${parts.join('|')})\\b`,
], {
  cwd: new URL('../app/', import.meta.url),
  stdio: 'inherit',
  env: {
    ...process.env,
    ROADWRIGHT_OUTPUT: resolve(dir),
    ROADWRIGHT_SHOTS: words.includes('shots') ? '1' : '',
    ROADWRIGHT_MODE: only ?? '',
  },
});
if (result.error) throw result.error;
process.exitCode = result.status ?? 1;
