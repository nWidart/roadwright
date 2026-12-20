import test from 'node:test';
import assert from 'node:assert/strict';
import { readPosts } from '../site/posts.mjs';

const post = (date, extra = '') => `---
title: A bridge & a bend
platform: web
date: ${date}
label: v1.0
summary: "What's new <today>?"
${extra}---
## Changes

- **Build** a bridge
- Turn a corner

<script>alert(1)</script>
`;

test('one Markdown file supplies both a dated listing and a static article', () => {
  const posts = readPosts({
    'older.md': post('2026-01-01'),
    'bridge.md': post('2026-12-20'),
    'draft.md': post('2027-01-01', 'draft: true\n'),
  });
  assert.deepEqual(posts.map(p => p.slug), ['bridge', 'older']);
  assert.match(posts[0].body, /<h2>Changes<\/h2>/);
  assert.match(posts[0].body, /<li><strong>Build<\/strong>/);
  assert.doesNotMatch(posts[0].body, /<script>/);
  assert.equal(posts[0].title, 'A bridge &amp; a bend');
  assert.match(posts[0].summary, /&lt;today&gt;/);
  assert.equal(posts[0].displayDate, '20 Dec 2026');
});

test('reject invalid posts with the filename so the author can fix them', () => {
  const valid = post('2026-12-20');
  for (const source of [
    'no metadata', post('2026-02-31'), valid.replace('web', 'unknown'),
    valid.replace('title:', 'name:'), valid.split('##')[0], post('2026-12-20', 'draft: yes\n'),
  ]) {
    assert.throws(() => readPosts({ 'broken.md': source }), /broken.md/);
  }
  assert.throws(() => readPosts({ 'Bad URL.md': valid }), /Bad URL.md/);
});

test('authors can preview a labelled draft without publishing it', () => {
  const files = { 'upcoming.md': post('2026-12-20', 'draft: true\n') };
  assert.deepEqual(readPosts(files), []);
  assert.match(readPosts(files, { drafts: true })[0].label, /Draft/);
});
