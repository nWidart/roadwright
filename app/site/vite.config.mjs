import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { defineConfig } from 'vite';
import { alderhaven } from './alderhaven.mjs';

const root = fileURLToPath(new URL('.', import.meta.url));
const scenarios = JSON.parse(readFileSync(root + '../src/towns/scenarios.json', 'utf8'));
const town = alderhaven();
const pages = { Home: '', Gallery: 'gallery/', Challenges: 'challenges/' };

function challenge({ id, name, goal, water, roads, homes, jobs }) {
  return `<a class="challenge" href="https://playroadwright.com/?scenario=${id}">
    <svg viewBox="0 0 96 64" fill="none" aria-hidden="true">
      ${water ? `<path d="${water}" stroke="#2682ad" stroke-width="14"/>` : ''}
      <path d="${roads}" stroke="#ffca65" stroke-width="4"/>
      <path d="${homes}" stroke="#e88468" stroke-width="5" stroke-dasharray="4 2"/>
      <path d="${jobs}" stroke="#9bbdea" stroke-width="5" stroke-dasharray="5 2"/>
    </svg>
    <div><strong>${name}</strong><p>${goal}</p></div>
    <span class="more">Play <span aria-hidden="true">↗</span></span>
  </a>`;
}

// Static navigation works both at /about/ and on a host of its own.
function layout(html, { filename }) {
  const folder = filename.slice(root.length, -'index.html'.length);
  const base = folder ? '../' : './';
  const links = Object.entries(pages).map(([label, path]) =>
    `<a href="${base}${path}"${folder === path ? ' aria-current="page"' : ''}>${label}</a>`
  ).join('');
  return html.replace('<!-- header -->', `
    <a class="skip" href="#main">Skip to content</a>
    <header>
      <a class="brand" href="${base}"><img width="40" height="40" src="${base}sign.svg" alt="">Roadwright</a>
      <nav aria-label="Main">${links}</nav>
    </header>`)
    .replace('<!-- footer -->', `
    <footer>
      <a href="${base}">Roadwright</a>
      <a href="https://playroadwright.com/privacy/">Privacy</a>
      <a href="https://playroadwright.com/terms/">Terms</a>
    </footer>`)
    .replace('<!-- people -->', town.people.toLocaleString('en-US'))
    .replace('<!-- challenges -->', scenarios.map(challenge).join('\n'));
}

export default defineConfig({
  root,
  base: './',
  appType: 'mpa',
  plugins: [{
    name: 'roadwright-site',
    transformIndexHtml: { order: 'pre', handler: layout },
    resolveId(id) { if (id === 'virtual:alderhaven') return '\0' + id; },
    load(id) { if (id === '\0virtual:alderhaven') return 'export default ' + JSON.stringify(town); },
  }],
  build: {
    outDir: '../dist/about',
    emptyOutDir: true,
    rolldownOptions: { input: Object.values(pages).map(path => root + path + 'index.html') },
  },
});
