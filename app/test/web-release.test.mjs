import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { parse } from 'yaml';

const workflow = parse(readFileSync(new URL('../../.github/workflows/pages.yml', import.meta.url), 'utf8'));
const { build, publish, cloudflare } = workflow.jobs;

test('web previews run checks with read-only permissions and skip publication', () => {
  assert.deepEqual(Object.keys(workflow.on), ['workflow_dispatch']);
  assert.equal(workflow.on.workflow_dispatch.inputs.dry_run.default, true);
  assert.equal(build.if, "github.ref == 'refs/heads/main'");
  assert.equal(workflow.permissions.contents, 'read');
  assert.equal(build.permissions?.contents ?? 'read', 'read');
  assert.equal(publish.if, '${{ !inputs.dry_run && !inputs.website_only }}');
  assert.match(cloudflare.if, /!inputs.dry_run/);
  assert.equal(cloudflare.environment, 'web');
});

test('website recovery selects the newest published web game across release pages', () => {
  const script = build.steps.find(step => step.id === 'game').run;
  const select = pages => execFileSync('bash', ['-eo', 'pipefail', '-c', `
    gh() { cat; }
    GITHUB_OUTPUT=$(mktemp)
    trap 'rm -f "$GITHUB_OUTPUT"' EXIT
    GITHUB_STEP_SUMMARY=/dev/null
    ${script}
    cat "$GITHUB_OUTPUT"
  `], { input: JSON.stringify(pages), encoding: 'utf8', stdio: ['pipe', 'pipe', 'pipe'] }).trim();
  const release = (tag_name, day, extra) => ({ tag_name, published_at: `2026-12-${day}T00:00:00Z`, ...extra });
  const other = [release('ios-v3.0.0-b9', 18), release('android-v2.0.0-b8', 17),
    release('web-v2.0.0', 16, { draft: true }), release('web-v1.0.1', 15, { prerelease: true })];
  const legacy = release('v0.6.0', 12);
  assert.equal(select([other, [legacy]]), 'tag=v0.6.0');
  assert.equal(select([other, [legacy, release('web-v0.7.0', 13)]]), 'tag=web-v0.7.0');
  assert.throws(() => select([other]));
});

test('website recovery rejects a game whose service worker differs from production', () => {
  const step = build.steps.find(step => step.env?.TAG === '${{ steps.game.outputs.tag }}');
  const check = worker => execFileSync('bash', ['-eo', 'pipefail', '-c', `
    TAG=web-v1.2.3
    gh() { [[ "$*" == "release download web-v1.2.3 --pattern roadwright.zip" ]]; }
    unzip() { [[ "$*" == "-q roadwright.zip -d app/dist" ]]; }
    curl() { echo live; }
    cmp() { [[ "$*" == "- app/dist/sw.js" ]] && command cmp - <(echo "$WORKER"); }
    ${step.run}
  `], { env: { ...process.env, WORKER: worker }, stdio: 'pipe' });
  check('live');
  assert.throws(() => check('stale'));
});
