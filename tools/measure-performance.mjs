// Run from app/ with its own Vite and Playwright versions.
import { createRequire } from 'node:module';
import { execFile } from 'node:child_process';
import { promisify } from 'node:util';
import { pathToFileURL } from 'node:url';

const require = createRequire(process.cwd() + '/package.json');
const { preview } = await import(pathToFileURL(require.resolve('vite')));
const port = Number(process.env.PORT ?? 4173);
const server = await preview({ preview: { port, strictPort: true } });
try {
  for (const run of [1, 2]) {
    const { stdout } = await promisify(execFile)(process.execPath, ['../tools/benchmark.mjs', process.argv[2] + '/' + run]);
    console.log(stdout);
  }
} finally {
  await server.close();
}
