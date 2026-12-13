import { createHash } from 'node:crypto';
import { join } from 'node:path';
import { readdir, readFile, stat, writeFile } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import { defineConfig, type Plugin } from 'vite';

/** The files the game is tuned by: see `src/tuning.ts`. */
const TUNING = fileURLToPath(new URL('../tuning/', import.meta.url));

/** Writes `value` as JSON the way the tuning files are written: a list or
 *  a group with no group in it on one line, so that each building is one
 *  line of the file. */
function format(value: unknown, indent = ''): string {
  if (typeof value !== 'object' || value === null) return JSON.stringify(value);
  const inner = indent + '  ';
  const flat = !Object.values(value).some((each) => typeof each === 'object' && each !== null && !Array.isArray(each));
  const entries = Array.isArray(value)
    ? value.map((each) => format(each, inner))
    : Object.entries(value).map(([key, each]) => `${JSON.stringify(key)}: ${format(each, inner)}`);
  const [open, close] = Array.isArray(value) ? ['[', ']'] : ['{', '}'];
  if (flat && indent) return `${open}${entries.join(', ')}${close}`;
  return `${open}\n${entries.map((entry) => inner + entry).join(',\n')}\n${indent}${close}`;
}

/** Lets the admin panel save the tuning files, while the game is served
 *  for making it: `POST /admin/save` with `{ page: file, ... }` writes each
 *  `tuning/<page>.json`. Only files that are there already are written. */
function saveTuning(): Plugin {
  return {
    name: 'save-tuning',
    apply: 'serve',
    configureServer(server) {
      server.middlewares.use('/admin/save', async (request, response) => {
        const answer = (status: number, text = '') => {
          response.statusCode = status;
          response.end(text);
        };
        if (request.method !== 'POST') return answer(405);
        let body = '';
        for await (const chunk of request) body += chunk;
        try {
          const files: Record<string, unknown> = JSON.parse(body);
          const pages = (await readdir(TUNING)).map((name) => name.replace(/\.json$/, ''));
          const unknown = Object.keys(files).find((page) => !pages.includes(page));
          if (unknown !== undefined) return answer(404, `There is no tuning file for ${unknown}.`);
          for (const [page, file] of Object.entries(files)) {
            await writeFile(`${TUNING}${page}.json`, format(file) + '\n');
          }
          answer(204);
        } catch (error) {
          answer(400, String(error));
        }
      });
    },
  };
}

// Include public files as well as Vite's hashed output. A change to either
// installs a new cache, even when only a sound or an icon changed.
function offlineGame(): Plugin {
  return {
    name: 'offline-game',
    apply: 'build',
    async writeBundle({ dir }) {
      const worker = await readFile(new URL('./service-worker.js', import.meta.url), 'utf8');
      const hash = createHash('sha256').update(worker);
      const files: string[] = [];
      for (const name of (await readdir(dir!, { recursive: true })).sort()) {
        const path = join(dir!, name);
        if (name === 'sw.js' || !(await stat(path)).isFile()) continue;
        files.push(name.replaceAll('\\', '/'));
        hash.update(name).update(await readFile(path));
      }
      const version = hash.digest('hex').slice(0, 16);
      const index = join(dir!, 'index.html');
      const html = await readFile(index, 'utf8');
      await writeFile(index, html.replace('__ROADWRIGHT_BUILD__', version.slice(0, 8)));
      await writeFile(join(dir!, 'sw.js'),
        `const VERSION = '${version}', FILES = ${JSON.stringify(files)};\n${worker}`);
    },
  };
}

// Use relative paths, so the built game works from any folder, such as
// the project page at https://nwidart.github.io/roadwright/.
export default defineConfig({
  base: './',
  plugins: [saveTuning(), offlineGame()],
  server: {
    // The tuning files are outside the app.
    fs: { allow: ['.', TUNING] },
  },
});
