import { readdirSync, readFileSync } from 'node:fs';
import MarkdownIt from 'markdown-it';
import { parse } from 'yaml';

const markdown = new MarkdownIt();
const escape = markdown.utils.escapeHtml;
const platforms = { web: 'Web', ios: 'iOS', android: 'Android' };
const dates = new Intl.DateTimeFormat('en-GB', {
  day: 'numeric', month: 'short', year: 'numeric', timeZone: 'UTC',
});

function parsePost(filename, source, drafts) {
  const match = /^---\n([\s\S]*?)\n---\n([\s\S]*)$/.exec(source.replaceAll('\r\n', '\n'));
  if (!match) throw Error('Start with YAML metadata between two --- lines.');
  const metadata = parse(match[1]);
  const { title, date, summary, label, platform, draft = false } = metadata;
  if (typeof draft !== 'boolean') throw Error('Use true or false for draft.');
  if (draft && !drafts) return;
  if (!/^[a-z0-9]+(-[a-z0-9]+)*\.md$/.test(filename)) throw Error('Use a lowercase, hyphenated filename.');
  for (const key of ['title', 'date', 'summary', 'label', 'platform']) {
    if (typeof metadata[key] !== 'string' || !metadata[key].trim()) throw Error('Missing or invalid ' + key);
  }
  if (!Object.hasOwn(platforms, platform)) throw Error('Platform must be web, ios or android.');
  const day = new Date(date);
  if (!Number.isFinite(+day) || day.toISOString().slice(0, 10) !== date) throw Error('Use a valid YYYY-MM-DD date.');
  if (!match[2].trim()) throw Error('Missing post body.');
  return {
    slug: filename.slice(0, -3), date, displayDate: dates.format(day), platform,
    label: platforms[platform] + ' · ' + escape(label) + (draft ? ' · Draft' : ''),
    title: escape(title), summary: escape(summary),
    body: markdown.render(match[2]),
  };
}

export function readPosts(files, { drafts = false } = {}) {
  const posts = [];
  for (const [filename, source] of Object.entries(files)) {
    try {
      const post = parsePost(filename, source, drafts);
      if (post) posts.push(post);
    } catch (error) {
      throw Error(filename + ': ' + error.message, { cause: error });
    }
  }
  const order = Object.keys(platforms);
  return posts.sort((a, b) => b.date.localeCompare(a.date)
    || order.indexOf(a.platform) - order.indexOf(b.platform)
    || a.slug.localeCompare(b.slug));
}

export function loadPosts(directory, options) {
  const files = readdirSync(directory).filter(name => name.endsWith('.md'));
  return readPosts(Object.fromEntries(files.map(name => [name, readFileSync(directory + name, 'utf8')])), options);
}

function byline(post) {
  return `<div class="byline"><strong>${post.label}</strong><time datetime="${post.date}">${post.displayDate}</time></div>`;
}

export function listing(post) {
  return `<article data-platform="${post.platform}">
    ${byline(post)}
    <div>
      <h2><a href="./${post.slug}/">${post.title}</a></h2>
      <p>${post.summary}</p>
    </div>
    <span aria-hidden="true">→</span>
  </article>`;
}

export function article(post) {
  return `<!doctype html>
<html lang="en">
  <head>
    <meta charset="UTF-8">
    <meta name="viewport" content="width=device-width, initial-scale=1">
    <meta name="theme-color" content="#08132b">
    <title>${post.title} · Roadwright</title>
    <meta name="description" content="${post.summary}">
    <link rel="icon" href="../../sign.svg">
    <link rel="stylesheet" href="../../site.css">
    <link rel="stylesheet" href="../updates.css">
  </head>
  <body>
    <!-- header -->
    <main id="main" class="post">
      <article data-platform="${post.platform}">
        <a class="back" href="../#${post.platform}"><span aria-hidden="true">←</span> Game updates</a>
        ${byline(post)}
        <h1>${post.title}</h1>
        <p class="lead">${post.summary}</p>
        <div class="post-body">${post.body}</div>
      </article>
      <a class="text-link" href="../">All updates <span aria-hidden="true">→</span></a>
    </main>
    <!-- footer -->
  </body>
</html>`;
}
