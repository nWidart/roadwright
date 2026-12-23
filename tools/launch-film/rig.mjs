// Runs the real game on a clock that only moves when a frame is asked for,
// so a take is always 60 frames a second however long a frame takes to draw.
import { spawn } from 'node:child_process';
import { once } from 'node:events';
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';
import { launchOptions } from '../../app/browser/browser.mjs';

const root = fileURLToPath(new URL('../../', import.meta.url));
const app = createRequire(root + 'app/package.json');
const { chromium } = app('@playwright/test');

const FPS = 60, WIDTH = 1280, HEIGHT = 720;

/** Serve the game from source, with its town and camera within reach. */
export async function serve(port) {
  const { createServer } = await import(app.resolve('vite'));
  const server = await createServer({
    root: root + 'app/', configFile: false, envDir: false, logLevel: 'error',
    cacheDir: root + 'target/film/vite',
    optimizeDeps: { entries: ['src/main.ts'] },
    server: { host: '127.0.0.1', port, strictPort: true, hmr: false, watch: null, fs: { allow: [root] } },
    plugins: [{
      name: 'film',
      transform(code, id) {
        if (id.endsWith('/src/main.ts')) {
          return code + '\nwindow.film = { app, sim, scene, view };';
        }
      },
    }],
  });
  await server.listen();
  return server;
}

/** Take over every clock on the page once it has loaded. */
function clock() {
  const real = { now: performance.now.bind(performance), raf: requestAnimationFrame.bind(window) };
  let held = false, now = 0, base = 0, id = 1;
  let queue = new Map();
  const date = Date.now.bind(Date);
  let started = 0;
  performance.now = () => held ? now : real.now();
  Date.now = () => held ? started + now - base : date();
  window.requestAnimationFrame = (run) => {
    if (!held) return real.raf(run);
    queue.set(++id, run);
    return id;
  };
  const cancel = cancelAnimationFrame.bind(window);
  window.cancelAnimationFrame = (n) => { if (!queue.delete(n)) cancel(n); };
  // Timers count film time too, so a note stays up for as long as in play.
  const timers = new Map();
  const later = setTimeout.bind(window), drop = clearTimeout.bind(window);
  window.setTimeout = (run, wait = 0, ...args) => {
    if (!held) return later(run, wait, ...args);
    timers.set(++id + 1e9, { at: now + wait, run: () => run(...args) });
    return id + 1e9;
  };
  window.clearTimeout = (n) => { if (!timers.delete(n)) drop(n); };
  const animations = new WeakMap();
  window.filmHold = () => {
    held = true;
    now = base = real.now();
    started = date();
    // The frame the page already asked for joins the queue.
  };
  window.filmTick = (ms) => {
    now += ms;
    for (const [key, timer] of [...timers]) if (timer.at <= now) { timers.delete(key); timer.run(); }
    const due = queue;
    queue = new Map();
    for (const run of due.values()) run(now);
    for (const animation of document.getAnimations()) {
      if (!animations.has(animation)) {
        animation.pause();
        animations.set(animation, now - (Number(animation.currentTime) || 0));
      }
      const time = now - animations.get(animation);
      const end = animation.effect.getComputedTiming().endTime;
      if (time >= end) animation.finish();
      else animation.currentTime = time;
    }
  };
}

let browser;
export async function start() {
  browser ??= await chromium.launch({
    ...launchOptions,
    args: ['--mute-audio', '--use-angle=metal', '--enable-gpu', '--ignore-gpu-blocklist', '--force-color-profile=srgb',
      '--disable-background-timer-throttling', '--disable-renderer-backgrounding'],
  });
  return browser;
}
export async function stop() { await browser?.close(); browser = undefined; }

/** Open a kept town in the game, with a pointer the pictures can show. */
export async function open(port, { town, scale, storage }) {
  const context = await (await start()).newContext({ viewport: { width: WIDTH, height: HEIGHT }, deviceScaleFactor: scale, serviceWorkers: 'block' });
  const page = await context.newPage();
  page.on('pageerror', error => console.error('page:', error.message));
  await page.addInitScript(clock);
  await page.addInitScript(({ town, storage }) => {
    localStorage.setItem('roadwright-muted', '1');
    // The town stands still until the take asks for time to pass.
    globalThis.roadwrightPace = 0;
    localStorage.setItem('roadwright.town', town);
    for (const [key, value] of Object.entries(storage)) localStorage.setItem(key, value);
  }, { town, storage });
  await page.goto(`http://127.0.0.1:${port}/?play`);
  await page.waitForFunction(() => window.film);
  await page.waitForTimeout(400);
  const cdp = await context.newCDPSession(page);
  await page.evaluate(() => {
    const hand = document.createElement('div');
    hand.id = 'film-pointer';
    hand.style.cssText = 'position:fixed;left:0;top:0;width:26px;height:26px;pointer-events:none;z-index:2147483647;display:none;filter:drop-shadow(0 1.5px 2px #0007)';
    hand.innerHTML = '<svg viewBox="0 0 26 26" width="26" height="26"><path d="M3 2v18.2l4.6-4.3 3 7 3.7-1.6-3-6.8h6.3z" fill="#fff" stroke="#101c38" stroke-width="1.6" stroke-linejoin="round"/></svg>';
    document.body.append(hand);
    addEventListener('pointermove', event => { hand.style.transform = `translate(${event.clientX - 3}px,${event.clientY - 2}px)`; }, true);
  });
  await page.evaluate(() => { window.filmHold(); film.app.ticker.stop(); film.app.ticker.start(); });
  return {
    page,
    showPointer: (on) => page.evaluate(on => { document.querySelector('#film-pointer').style.display = on ? '' : 'none'; }, on),
    tick: (count = 1) => page.evaluate(([count, ms]) => { while (count-- > 0) window.filmTick(ms); }, [count, 1000 / FPS]),
    picture: async () => Buffer.from((await cdp.send('Page.captureScreenshot', {
      format: 'jpeg', quality: 98, optimizeForSpeed: true, captureBeyondViewport: false,
      // Without this the picture comes back at half its real size.
      clip: { x: 0, y: 0, width: WIDTH, height: HEIGHT, scale },
    })).data, 'base64'),
    close: () => context.close(),
  };
}

/** Record `frames` frames to a movie. `each` runs before a frame is drawn. */
export async function record(rig, file, frames, each) {
  const encoder = spawn('ffmpeg', ['-y', '-v', 'error', '-f', 'image2pipe', '-c:v', 'mjpeg', '-framerate', String(FPS), '-i', '-',
    '-c:v', 'libx264', '-preset', 'veryfast', '-crf', '9', '-pix_fmt', 'yuv420p', '-color_range', 'tv',
    '-vf', 'scale=out_color_matrix=bt709:out_range=tv', '-colorspace', 'bt709', '-color_primaries', 'bt709', '-color_trc', 'bt709', file],
  { stdio: ['pipe', 'inherit', 'inherit'] });
  const done = once(encoder, 'exit');
  for (let i = 0; i < frames; i++) {
    await each(i, i / FPS);
    await rig.tick();
    const image = await rig.picture();
    if (!encoder.stdin.write(image)) await once(encoder.stdin, 'drain');
  }
  encoder.stdin.end();
  const [code] = await done;
  if (code) throw Error('ffmpeg failed on ' + file);
}

export function kept(level) {
  return readFileSync(`${root}app/src/towns/playtests/level-${level}.json`, 'utf8');
}

/** Eased progress from 0 to 1 between two times. */
export const ease = (t, from, to) => {
  const p = Math.max(0, Math.min(1, (t - from) / (to - from)));
  return p * p * p * (p * (6 * p - 15) + 10);
};
export const mix = (a, b, p) => a + (b - a) * p;
export { root };
