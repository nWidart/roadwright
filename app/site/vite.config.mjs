import { cpSync, readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { defineConfig } from 'vite';
import { alderhaven } from './alderhaven.mjs';

const root = fileURLToPath(new URL('.', import.meta.url));
const town = alderhaven();
const pages = { Home: '', Gallery: 'gallery/', iOS: 'ios/', Android: 'android/', Development: 'development/' };
const secondary = { Saves: 'saves/', Privacy: 'privacy/', Terms: 'terms/' };

// Use the same policy text and cross-links as the game's offline pages.
function policy(folder) {
  const page = readFileSync(root + '../public/' + folder + 'index.html', 'utf8');
  const content = page.match(/<article>([\s\S]+?)<\/article>/);
  if (!content) throw new Error('Missing policy text in ' + folder);
  return content[1];
}

// Keep links relative for local previews and the public site.
function layout(html, { filename }) {
  const folder = filename.slice(root.length, -'index.html'.length);
  const base = folder ? '../' : './';
  const links = entries => Object.entries(entries).map(([label, path]) =>
    `<a href="${base}${path}"${folder === path ? ' aria-current="page"' : ''}>${label}</a>`
  ).join('');
  return html.replace('<!-- header -->', `
    <a class="skip" href="#main">Skip to content</a>
    <header>
      <a class="brand" href="${base}"><img width="40" height="40" src="${base}sign.svg" alt="">Roadwright</a>
      <nav aria-label="Main">${links(pages)}</nav>
    </header>`)
    .replace('<!-- footer -->', `
    <footer>
      <a href="${base}">Roadwright</a>
      ${links(secondary)}
    </footer>`)
    .replace('<!-- people -->', town.people.toLocaleString('en-US'))
    .replace('<!-- policy -->', () => policy(folder));
}

export default defineConfig({
  root,
  base: './',
  appType: 'mpa',
  plugins: [{
    name: 'roadwright-site',
    // Existing towns live on the website origin. Keep the same tested game
    // build there under a narrower service worker scope for save recovery.
    writeBundle({ dir }) {
      cpSync(root + '../dist', dir + '/previous', { recursive: true });
    },
    transformIndexHtml: { order: 'pre', handler: layout },
    resolveId(id) { if (id === 'virtual:alderhaven') return '\0' + id; },
    load(id) { if (id === '\0virtual:alderhaven') return 'export default ' + JSON.stringify(town); },
  }],
  build: {
    outDir: '../dist-site',
    emptyOutDir: true,
    rolldownOptions: { input: Object.values({ ...pages, ...secondary }).map(path => root + path + 'index.html') },
  },
});
