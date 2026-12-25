import { cpSync, readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { defineConfig } from 'vite';
import { article, listing, loadPosts } from './posts.mjs';
import { alderhaven } from './alderhaven.mjs';

const root = fileURLToPath(new URL('.', import.meta.url));
const town = alderhaven();
const directory = root + 'posts/';
const posts = loadPosts(directory);
const articles = new Map(posts.map(post => [root + 'development/' + post.slug + '/index.html', post]));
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
function layout(html, { filename, server }) {
  const folder = filename.slice(root.length, -'index.html'.length);
  const sections = folder.split('/').filter(Boolean);
  const base = '../'.repeat(sections.length) || './';
  const current = sections.length ? sections[0] + '/' : '';
  const links = entries => Object.entries(entries).map(([label, path]) =>
    `<a href="${base}${path}"${path === current ? ' aria-current="page"' : ''}>${label}</a>`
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
    .replace('<!-- posts -->', () => {
      const feed = server ? loadPosts(directory, { drafts: true }) : posts;
      return feed.map(listing).join('\n');
    })
    .replace('<!-- people -->', town.people.toLocaleString('en-US'))
    .replace('<!-- policy -->', () => policy(folder));
}

export default defineConfig({
  root,
  base: './',
  appType: 'mpa',
  plugins: [{
    name: 'roadwright-site',
    enforce: 'pre',
    // Serve the same generated article HTML in development and production.
    configureServer(server) {
      server.watcher.add(directory);
      server.watcher.on('all', (_, file) => {
        if (file.startsWith(directory) && file.endsWith('.md')) server.ws.send({ type: 'full-reload' });
      });
      server.middlewares.use(async (request, response, next) => {
        const path = request.url.split('?')[0];
        const match = /^\/development\/([a-z0-9-]+)\/$/.exec(path);
        if (!match) return next();
        try {
          const page = loadPosts(directory, { drafts: true }).find(post => post.slug === match[1]);
          if (!page) return next();
          const html = await server.transformIndexHtml(path + 'index.html', article(page));
          response.setHeader('Content-Type', 'text/html; charset=utf-8');
          response.end(html);
        } catch (error) {
          next(error);
        }
      });
    },
    // Existing towns live on the website origin. Keep the same tested game
    // build there under a narrower service worker scope for save recovery.
    writeBundle({ dir }) {
      cpSync(root + '../dist', dir + '/previous', { recursive: true });
    },
    transformIndexHtml: { order: 'pre', handler: layout },
    resolveId(id) {
      if (articles.has(id)) return id;
      if (id === 'virtual:alderhaven') return '\0' + id;
    },
    load(id) {
      if (articles.has(id)) return article(articles.get(id));
      if (id === '\0virtual:alderhaven') return 'export default ' + JSON.stringify(town);
    },
  }],
  build: {
    outDir: '../dist-site',
    emptyOutDir: true,
    rolldownOptions: {
      input: [
        ...Object.values({ ...pages, ...secondary }).map(path => root + path + 'index.html'),
        // Not in the menus: the privacy policy, the Android app and Google Play link here.
        root + 'delete-account/index.html',
        ...articles.keys(),
      ],
    },
  },
});
