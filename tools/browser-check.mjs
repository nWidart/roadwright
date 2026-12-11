// Plays the game in headless Chrome and says what does not work. Each part
// of the check runs in a Chrome of its own, all at the same time: the
// first is driven through DEBUG_PORT, the next through the port after it,
// and so on.
//
//   node tools/browser-check.mjs <folder> [quick|desktop|letters|card|short|brush] [shots]
//
// `quick` leaves out the parts that take days of play: the letters and how
// long the day's card stays. `desktop`, `letters`, `card`, `short` and
// `brush` run that part alone. With `shots` each part keeps pictures of what it does in the
// folder; with no `shots` it takes none.
import { fork } from 'node:child_process';

const ALONE = ['desktop', 'letters', 'card', 'short', 'brush'];
const [dir, ...words] = process.argv.slice(2);
const only = words.find((word) => word !== 'shots');
if (!dir || words.some((word) => ![...ALONE, 'quick', 'shots'].includes(word))) {
  console.error('usage: node tools/browser-check.mjs <folder> [quick|desktop|letters|card|short|brush] [shots]');
  process.exit(2);
}
const parts = ALONE.includes(only) ? [only]
  : only === 'quick' ? ['town', 'short', 'brush']
  : ['town', 'card', 'letters', 'short', 'brush'];
const debugPort = Number(process.env.DEBUG_PORT ?? 9333);
const started = Date.now();
const problems = [];

/** Runs `part` in a process of its own, and gives what it said when it is
 *  done, so that the words of the parts do not mix. */
const run = (part, at) => new Promise((done) => {
  const child = fork(new URL('./check-part.mjs', import.meta.url), [part, dir, ...words], {
    env: { ...process.env, DEBUG_PORT: String(debugPort + at) },
    silent: true,
  });
  let said = '';
  let found = null;
  child.stdout.on('data', (chunk) => (said += chunk));
  child.stderr.on('data', (chunk) => (said += chunk));
  child.on('message', (message) => (found = message));
  child.on('exit', (code) => {
    console.log(`== ${part}, done after ${Math.round((Date.now() - started) / 1000)} s`);
    process.stdout.write(said);
    problems.push(...(found ?? [`the ${part} part ended with code ${code} before it was done`]));
    done();
  });
});

await Promise.all(parts.map(run));
console.log('problems  :', problems.length ? problems : 'none');
if (problems.length) process.exitCode = 1;
