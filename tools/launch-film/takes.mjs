// Records every shot of the launch film from the real game.
//   bun tools/launch-film/takes.mjs            all takes
//   bun tools/launch-film/takes.mjs story bus  only these
//   DRAFT=1 ...                                one small still in twenty
// Movies and their logs land in target/film/takes.
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { initSync, Sim } from '../../app/src/pkg/sim_wasm.js';
import { serve, open, start, stop, record, kept, ease, mix, root } from './rig.mjs';

initSync({ module: readFileSync(root + 'app/src/pkg/sim_wasm_bg.wasm') });
const OUT = root + 'target/film/takes/';
mkdirSync(OUT, { recursive: true });
const DRAFT = Boolean(process.env.DRAFT);
const port = Number(process.env.PORT ?? 4401);
const BEAT = 0.55514, BAR = 4 * BEAT;
const TURN = Math.PI / 4;

/** Which parts of the page show. The map is always there. */
const LOOKS = {
  map: 'body > :not(canvas, #film-pointer) { visibility: hidden !important }',
  chips: 'body > :not(canvas, #film-pointer, #note) { visibility: hidden !important } #note, #note * { visibility: visible }',
  // The day card is one a player closes. It comes back every morning.
  all: '#day-card { display: none !important }',
};
LOOKS.panel = LOOKS.chips + ' body #phases, body #phases *, body #inspector, body #inspector * { visibility: visible !important }';

async function town(level, steps, { angle = TURN, elevation = 0.68, look = 'map', scale = DRAFT ? 0.75 : 2 } = {}) {
  const rig = await open(port, { town: kept(level), scale, storage: { 'roadwright.view': JSON.stringify({ angle, elevation }) } });
  const { page } = rig;
  await page.evaluate(() => {
    // Count steps, so a take can be tied to an exact moment in the town.
    const { sim } = film;
    window.steps = 0;
    for (const name of ['step', 'follow_step']) {
      const run = sim[name].bind(sim);
      sim[name] = (...args) => { const done = run(...args); if (name === 'step' || done) window.steps++; return done; };
    }
    window.edits = [];
    for (const name of ['demolish_building', 'roundabout_build']) {
      const run = sim[name].bind(sim);
      sim[name] = (...args) => { window.edits.push({ step: window.steps, name, args }); return run(...args); };
    }
    document.head.append(Object.assign(document.createElement('style'), { id: 'film-look' }));
    window.filmLook = (camera) => {
      const p = film.view.projection;
      const [x, y, zoom, angle, elevation] = camera;
      if (Math.abs(p.angle - angle) > 1e-5 || Math.abs(p.elevation - elevation) > 1e-5) {
        film.view.orbit((angle - p.angle) / 0.008, (elevation - p.elevation) / 0.005);
      }
      film.view.restoreCamera({ x, y, zoom });
    };
    // The town's own measure of the drivers held up at one junction.
    window.heldAt = (x, y) => {
      const w = film.sim.worst_junctions(200);
      let n = 0;
      for (let i = 0; i < w.length; i += 4) if (Math.hypot(w[i] - x, w[i + 1] - y) < 60) n += w[i + 3] / 60;
      return n;
    };
  });
  rig.look = (name) => page.evaluate(css => { document.querySelector('#film-look').textContent = css + ' canvas { outline: none !important }'; }, LOOKS[name]);
  rig.run = (count) => page.evaluate(count => { while (count-- > 0) film.sim.step(); }, count);
  rig.pace = (value) => page.evaluate(value => { globalThis.roadwrightPace = value; }, value);
  rig.at = (x, y) => page.evaluate(([x, y]) => { const p = film.scene.map.toGlobal({ x, y }); return [p.x, p.y]; }, [x, y]);
  rig.spot = async (target) => {
    if (typeof target === 'string') {
      const box = await page.locator(target).first().boundingBox();
      return [box.x + box.width / 2, box.y + box.height / 2];
    }
    return target.px ? target.px : rig.at(...target);
  };
  rig.tidy = async () => {
    await rig.tick(2);
    await page.evaluate(() => {
      const card = document.querySelector('#day-card');
      if (!card.hidden) card.querySelector('.close').click();
      const goals = document.querySelector('#mission-toggle');
      if (goals?.getAttribute('aria-label').startsWith('Collapse')) goals.click();
    });
    await rig.tick(2);
  };
  await rig.look(look);
  await rig.pace(2);
  await rig.run(steps);
  await rig.tidy();
  return rig;
}

/** The boxes round some words in the open panel, one for each line. */
function wordsAt(words) {
  const panel = document.querySelector('#inspector');
  const walk = document.createTreeWalker(panel, NodeFilter.SHOW_TEXT);
  while (walk.nextNode()) {
    const at = walk.currentNode.data.indexOf(words);
    if (at < 0) continue;
    const range = document.createRange();
    range.setStart(walk.currentNode, at);
    range.setEnd(walk.currentNode, at + words.length);
    return Array.from(range.getClientRects(), r => [r.x, r.y, r.width, r.height].map(v => +v.toFixed(1)));
  }
}

/**
 * Record one take. `camera(t)` gives x, y, zoom, angle and tilt. `pointer`
 * is a list of [time, place]; it glides to arrive at each time. `cues` is a
 * list of [time, action, name]; the time each one ran goes in the log.
 * `held` logs the cars held up at a junction, `track` where a place on the
 * map is on screen, and `find` where some words in a panel are, so the edit
 * can count them and point at them.
 */
async function shoot(rig, name, seconds, { camera, pointer = [], cues = [], held, track, find = [] }) {
  const { page } = rig;
  const frames = Math.round(seconds * 60);
  const log = { frames, cues: [], held: [], track: [], pointer: [], find: {} };
  const waiting = [...cues].sort((a, b) => a[0] - b[0]);
  // Where the pointer is: hold at a place, then ease to the next one so it
  // gets there just before that place's time.
  const steer = async (t) => {
    const go = spot => { log.pointer.push(spot.map(v => +v.toFixed(1))); return page.mouse.move(...spot); };
    if (typeof pointer === 'function') return go(await rig.spot(pointer(t)));
    if (!pointer.length) return;
    let k = 0;
    while (k + 1 < pointer.length && t >= pointer[k + 1][0]) k++;
    const here = pointer[k], next = pointer[k + 1];
    // Buttons can move when a panel changes, so look for them every time.
    let spot = await rig.spot(here[1]);
    if (next) {
      const travel = next[2] ?? 0.42, p = ease(t, next[0] - travel, next[0]);
      if (p > 0) {
        const to = await rig.spot(next[1]);
        const bow = Math.sin(p * Math.PI) * Math.min(26, Math.hypot(to[0] - spot[0], to[1] - spot[1]) * 0.08);
        spot = [mix(spot[0], to[0], p), mix(spot[1], to[1], p) - bow];
      }
    }
    await go(spot);
  };
  const run = async (i, t) => {
    await page.evaluate(c => window.filmLook(c), camera(t));
    await steer(t);
    while (waiting.length && waiting[0][0] <= t + 1e-6) {
      const [, act, label] = waiting.shift();
      await act(rig, t);
      const [step, note] = await page.evaluate(() => [window.steps, document.querySelector('#note')?.innerText.replaceAll('\n', ' | ')]);
      log.cues.push({ frame: i, t: +t.toFixed(3), label, step, note });
    }
    if (held) log.held.push(+(await page.evaluate(held => window.heldAt(...held), held)).toFixed(2));
    if (track) log.track.push((await rig.at(...track)).map(v => +v.toFixed(2)));
    for (const words of find) {
      const box = await page.evaluate(wordsAt, words);
      if (box && JSON.stringify(log.find[words]?.at(-1)?.box) !== JSON.stringify(box)) (log.find[words] ??= []).push({ frame: i, box });
    }
  };
  const started = Date.now();
  if (DRAFT) {
    for (let i = 0; i < frames; i++) {
      await run(i, i / 60); await rig.tick();
      if (i % 20 === 0) writeFileSync(`${OUT}d-${name}-${String(i).padStart(4, '0')}.jpg`, await rig.picture());
    }
  } else await record(rig, `${OUT}${name}.mp4`, frames, run);
  writeFileSync(`${OUT}${name}.json`, JSON.stringify(log));
  console.log(name, frames, 'frames in', ((Date.now() - started) / 1000).toFixed(0), 's', JSON.stringify(log.cues.map(c => [c.t, c.label, c.step, c.note?.slice(0, 90)])));
}

/** Play the same town with the same edits again, watching one driver. */
function replay(level, edits, [step, x, y], done, limit) {
  const sim = Sim.load(Buffer.from(JSON.parse(kept(level)).game, 'base64'));
  sim.set_generated_play(true);
  const path = new Map(), todo = [...edits];
  for (let now = 0; now < limit; now++) {
    while (todo.length && todo[0].step === now) { const { name, args } = todo.shift(); sim[name](...args); }
    if (now === step) sim.pick(x, y, 3);
    if (now >= step) {
      const marks = sim.inspect_marks(), text = sim.inspect();
      for (let i = 0; i < marks.length; i += 3) if (marks[i + 2] === 0) path.set(now, Object.assign([marks[i], marks[i + 1]], { cars: sim.vehicle_count() }));
      if (now > step + 1500 && done.test(text.split('\n')[1])) return { at: now, path, text: text.replaceAll('\n', ' | ') };
    }
    sim.step();
  }
  throw Error('the trip never ended');
}

const press = async ({ page }) => { await page.mouse.down(); await page.mouse.up(); };
const key = (...codes) => async ({ page }) => { for (const code of codes) await page.keyboard.press(code); };
const click = (selector) => async ({ page }) => page.locator(selector).click({ force: true, noWaitAfter: true });
/** A camera that eases from one place to another between two times. */
const move = (a, b, t0, t1) => (t) => { const p = ease(t, t0, t1); return a.map((v, i) => i === 2 ? Math.exp(mix(Math.log(v), Math.log(b[i]), p)) : mix(v, b[i], p)); };
const drift = (camera, rate) => (t) => { const c = camera(t); return c.map((v, i) => v + (rate[i] ?? 0) * t); };

const JAM = [-543.3, -154.8];
const HOMES = [[-521, -139], [-565, -139]];

// B23: the same place at the same time of day, on both sides of a split.
const SAME = { step: 4470, camera: () => [-586.2, -159.1, 4.4, TURN, 0.66] }, DAY = 2400;

const takes = {
  /** The jam once more, from the place the next morning is seen from. */
  async before() {
    const rig = await town(18, SAME.step);
    await shoot(rig, 'before', BAR + 0.1, { held: JAM, camera: SAME.camera });
    await rig.close();
  },

  /** The jam, the edit and the traffic after it, all in one run of one town. */
  async story() {
    const rig = await town(18, 4430);
    const { page } = rig;
    // B0 and B1: along the queue, then up to see all of it.
    const near = [-566, -162.5, 25, TURN * 2, 0.45], back = [-600, -167, 17, TURN * 2, 0.47], wide = [-585, -168, 4.5, TURN, 0.66];
    await shoot(rig, 'jam', 2 * BAR + 0.4, {
      held: JAM,
      camera: t => t < BAR ? move(near, back, -0.6, BAR + 0.7)(t) : move(move(near, back, -0.6, BAR + 0.7)(BAR), wide, BAR, BAR + 1.5)(t),
    });
    // B2: ask one driver how the commute is going.
    await rig.look('all');
    await rig.showPointer(true);
    const seat = [-552, -158, 7, TURN, 0.66];
    await shoot(rig, 'noor-late', BAR + 0.2, {
      find: ['late. Missed the shift deadline.'], camera: () => seat,
      pointer: [[0, { px: [560, 470] }], [0.5, [-561.5, -153.4], 0.45], [1.15, { px: [700, 250] }, 0.45]],
      cues: [[0.55, press, 'pick']],
    });
    // B3 to B5: clear two homes, then put a roundabout in place of the junction.
    const desk = [-543, -166, 6.4, TURN, 0.68];
    const T = n => n * BEAT;
    await shoot(rig, 'redraw', 12 * BEAT, {
      held: JAM, camera: () => desk,
      pointer: [[0, { px: [700, 420] }], [T(0.9), HOMES[0], 0.4], [T(3.9), HOMES[1], 0.45], [T(6.5), { px: [505, 425] }, 0.6], [T(8.6), [-512, -176], 0.5], [T(10), JAM, 0.5]],
      cues: [[0.05, key('KeyX'), 'bulldoze'], [T(2), press, 'home 1'], [T(4), press, 'home 2'], [T(5), key('KeyI'), 'layouts'], [T(6), key('Digit2'), 'roundabout']],
    });
    // B6 and B7: build it on the beat, then let the traffic go.
    await rig.pace(4);
    const free = [-545, -158, 5.4, TURN + 0.5, 0.56];
    await shoot(rig, 'flow', 2 * BAR + 0.5, {
      held: JAM, track: JAM,
      camera: move(desk, free, 0.25, 2 * BAR + 0.5),
      pointer: [[0, JAM], [0.9, { px: [860, 560] }, 0.5]],
      cues: [[0, press, 'build'], [0.05, key('KeyV'), 'look'], [0.5, rig => rig.look('map'), 'hide the tools'], [0.5, rig => rig.showPointer(false), 'hide the pointer']],
    });
    // B21 and B22: the next morning, with the same driver.
    await rig.pace(2);
    const edits = await page.evaluate(() => window.edits);
    const trip = replay(18, edits, [4500, -559, -153], /^At work/, 9000);
    console.log('edits', JSON.stringify(edits), '\nNoor gets in at step', trip.at, trip.text);
    const lead = Math.round(3.4 * BEAT * 20), first = trip.at - lead;
    const stepTo = async step => rig.run(step - await page.evaluate(() => window.steps));
    await stepTo(SAME.step + DAY);
    await shoot(rig, 'after', BAR + 0.1, { held: JAM, camera: SAME.camera });
    await stepTo(first);
    console.log('cars on the road', await page.evaluate(() => film.sim.vehicle_count()), 'in the replay', trip.path.get(first)?.cars);
    await rig.look('all');
    await rig.tidy();
    await rig.showPointer(true);
    const car = trip.path.get(first + 16), calm = [-575, -168, 4.4, TURN, 0.66], beside = [car[0] + 22, car[1] - 6, 6.4, TURN, 0.66];
    await shoot(rig, 'noor-on-time', 2 * BAR + 0.4, {
      find: ['on time.'], camera: move(calm, beside, -0.3, 1),
      pointer: [[0, { px: [760, 520] }], [0.8, car, 0.6], [1.5, { px: [330, 420] }, 0.5]],
      cues: [[0.82, press, 'pick']],
    });
    await rig.close();
  },

  /** Drag one curved avenue across the river, then bend it again. */
  async bridge() {
    const rig = await town(10, 60, { angle: 1.25, elevation: 0.6, look: 'chips' });
    const a = [160, -747], b = [90, -1052], bow = 0.35;
    const c = [(a[0] + b[0]) / 2 - (b[1] - a[1]) * bow, (a[1] + b[1]) / 2 + (b[0] - a[0]) * bow];
    const curve = p => a.map((v, i) => (1 - p) ** 2 * v + 2 * p * (1 - p) * c[i] + p * p * b[i]);
    await rig.showPointer(true);
    await key('KeyR', 'Digit5')(rig);
    const middle = curve(0.5), pulled = [middle[0] - 95, middle[1] - 8];
    const between = (from, to, p) => from.map((v, i) => mix(v, to[i], p));
    const path = t => {
      const n = t / BEAT;
      // Off at once: a slow start would mean "aim the road", not "draw it".
      if (n < 2.8) return curve(Math.sin(Math.max(0, Math.min(1, (n - 0.3) / 2)) * Math.PI / 2));
      if (n < 3.5) return between(b, middle, ease(n, 2.8, 3.4));
      return between(middle, pulled, ease(n, 3.5, 4.8));
    };
    const grab = ({ page }) => page.mouse.down(), drop = ({ page }) => page.mouse.up();
    await shoot(rig, 'bridge', 6 * BEAT + 0.2, {
      camera: drift(() => [138, -885, 2.6, 1.25, 0.6], [0, 0, 0.03, 0.014, 0]),
      pointer: path,
      cues: [[0.28 * BEAT, grab, 'start'], [2.5 * BEAT, drop, 'built'], [2.8 * BEAT, key('KeyK'), 'reshape'], [3.48 * BEAT, grab, 'grab'], [5 * BEAT, drop, 'reshaped'], [5.3 * BEAT, key('KeyV'), 'look'], [5.3 * BEAT, rig => rig.showPointer(false), 'hide the pointer']],
    });
    // Later the same week, once people have found the new way over.
    const wait = await rig.page.evaluate(([x, y]) => {
      const { sim } = film;
      const spots = [];
      for (let d = -70; d <= 70; d += 7) for (let e = -14; e <= 14; e += 7) spots.push([x + e, y + d]);
      for (let i = 0; i < 9000; i++) {
        sim.step();
        if (i % 5) continue;
        const seen = new Set();
        for (const spot of spots) { sim.pick(...spot, 4); const text = sim.inspect(); if (text && !/^Road|^Junction/.test(text)) seen.add(text.split('\n')[0]); }
        if (seen.size >= 2) { sim.pick(1e5, 1e5, 1); return [i, [...seen], sim.clock()]; }
      }
      return null;
    }, pulled);
    console.log('on the bridge', JSON.stringify(wait));
    await rig.look('map');
    await shoot(rig, 'bridge-used', 2 * BEAT + 0.3, { camera: drift(() => [pulled[0] + 5, pulled[1] - 5, 7.5, 1.05, 0.5], [0, 0, 0.3, 0.08, 0]) });
    await rig.close();
  },

  /** Widen the bus street, then give the bus a lane each way. */
  async bus() {
    const rig = await town(25, 60, { angle: 0.5, look: 'all' });
    const { page } = rig;
    const mode = value => click(`#road-modes label:has(input[value="${value}"])`);
    await rig.showPointer(true);
    await key('KeyR')(rig); await rig.tick(2); await mode('upgrade')(rig); await key('Digit5')(rig);
    await rig.look('chips');
    const choose = value => ({ page }) => page.evaluate(value => document.querySelector(`#road-modes input[value="${value}"]`).click(), value);
    const near = [872, 1331, 4.6, 0.5, 0.68], close = [884, 1326, 7.4, 0.42, 0.6];
    await shoot(rig, 'bus', 8 * BEAT + 0.3, {
      camera: move(near, close, 5.2 * BEAT, 10 * BEAT),
      pointer: [[0, [893, 1318]], [3.4 * BEAT, [891, 1313.6], 0.35], [5.1 * BEAT, [889, 1321.6], 0.35], [6.4 * BEAT, { px: [700, 640] }, 0.4]],
      cues: [[BEAT, press, 'widen'], [2 * BEAT, choose('buslane'), 'bus lane'], [4 * BEAT, press, 'one way'], [5.4 * BEAT, press, 'other way'], [5.9 * BEAT, key('KeyV'), 'look'], [6.2 * BEAT, rig => rig.showPointer(false), 'hide the pointer']],
    });
    await rig.close();
  },

  /** Turn the green up while the queue waits. */
  async lights() {
    const rig = await town(18, 4300);
    const { page } = rig;
    await rig.look('all');
    await rig.showPointer(true);
    const view = [1020, -150, 6.4, TURN, 0.68];
    await page.evaluate(c => window.filmLook(c), view); await rig.tick(2);
    await key('KeyJ', 'Digit2')(rig); await rig.tick(4);
    for (let i = 0; i < 2; i++) { await page.mouse.move(...await rig.at(1004, -175)); await rig.tick(1); await press(rig); await rig.tick(6); }
    console.log(await page.evaluate(() => [...document.querySelectorAll('#phases button')].map(b => (b.getAttribute('aria-label') ?? b.textContent).slice(0, 60)).join(' / ')));
    const longer = 'button[aria-label="Longer green: From the north and south"]';
    await page.locator(longer).evaluate(button => button.scrollIntoView({ block: 'center' }));
    await rig.look('panel'); await rig.tick(4);
    await shoot(rig, 'lights', BAR + 0.3, {
      camera: () => view,
      pointer: [[0, { px: [980, 520] }], [0.7 * BEAT, longer, 0.36]],
      cues: [1, 2, 3].map(n => [n * BEAT, press, 'two more seconds']),
    });
    await rig.close();
  },

  /** One town, four ways to read it. */
  async layers() {
    const rig = await town(18, 4500);
    const show = value => ({ page }) => page.evaluate(value => document.querySelector(`#overlay-choices input[value="${value}"]`).click(), value);
    await shoot(rig, 'layers', 5 * BEAT, {
      camera: drift(() => [-480, -250, 2.35, TURN, 0.7], [0, 0, 0.03, 0.03, 0]),
      cues: ['congestion', 'noise', 'air', 'logistics'].map((name, i) => [Math.max(0, i * BEAT - 0.02), show(name), name]),
    });
    await rig.close();
  },

  /** Ask one driver why they left the usual road. */
  async memory() {
    // The click lands on step 6300. Aim behind the front bumper.
    const lead = 11, rig = await town(18, 6300 - lead - 1);
    await rig.look('panel');
    await rig.showPointer(true);
    const who = [1124.4, -374.8];
    await shoot(rig, 'memory', 2 * BAR + 0.4, {
      find: ['Trying a new way', 'Worst hold-up remembered: 193 s.'],
      camera: move([1118, -380, 9, TURN, 0.62], [1108, -440, 4, TURN + 0.1, 0.7], 2.4 * BEAT, 6 * BEAT),
      pointer: [[0, { px: [560, 480] }], [0.5, who, 0.4]],
      cues: [[0.55, press, 'pick'], [1.3, rig => rig.showPointer(false), 'hide the pointer'], [1.34, ({ page }) => page.mouse.move(1100, 130), 'let go']],
    });
    await rig.close();
  },

  /** Carry a cloverleaf to the motorway and set it down. */
  async leaf() {
    const rig = await town(25, 60, { angle: 0.5 });
    const { page } = rig;
    await rig.showPointer(true);
    await key('KeyI', 'Digit7')(rig);
    const spot = [0, -400];
    await page.mouse.move(...await rig.spot([-90, -110])); await rig.tick(2);
    // Start it turned, then square it up a degree at a time.
    const turns = 36;
    for (let i = 0; i < turns; i++) await page.keyboard.press('BracketLeft');
    await rig.tick(2);
    const square = Array.from({ length: turns }, (_, i) => [BEAT * (1.6 + 3 * Math.asin(2 * (i + 0.5) / turns - 1) / Math.PI + 1.5), key('BracketRight'), 'turn']);
    await shoot(rig, 'leaf', 2 * BAR, {
      camera: drift(() => [0, -400, 1.75, 0.5, 0.68], [0, 0, 0.01, 0.01, 0]),
      pointer: [[0, [-90, -110]], [2.6 * BEAT, spot, 1.35]],
      cues: [...square, [5 * BEAT, press, 'set down'], [6 * BEAT, ({ page }) => page.evaluate(() => [...document.querySelectorAll('#placement button')].find(b => /build|apply|place/i.test(b.textContent)).click()), 'build'], [6.1 * BEAT, key('KeyV'), 'look'], [6.1 * BEAT, rig => rig.showPointer(false), 'hide the pointer']],
    });
    await rig.close();
  },

  /** The name, drawn as on the website. */
  async brand() {
    const context = await (await start()).newContext({ viewport: { width: 1600, height: 640 }, deviceScaleFactor: 2 });
    const page = await context.newPage();
    const css = readFileSync(root + 'app/site/site.css', 'utf8');
    const family = css.match(/font: 500[^;]+;/)[0];
    await page.setContent(`<style>* { margin: 0 } body { ${family} background: transparent; color: #101c38 } div { display: inline-block; padding: 40px 60px; font-size: 260px; font-weight: 850; letter-spacing: -.06em; line-height: 1.2 }</style><div>Roadwright</div>`);
    await page.locator('div').screenshot({ path: OUT + 'name.png', omitBackground: true });
    await context.close();
  },

  /** From one junction, seen just as the last shot saw its own, out to the whole region. */
  async region() {
    const rig = await town(100, 900, { angle: 0.6 });
    await shoot(rig, 'region', 3 * BAR + 0.5, { camera: move([28.1, 158.5, 1.794, 0.544, 0.68], [0, 100, 0.165, 0.78, 0.72], 0.1, 3 * BAR + 0.3) });
    await rig.close();
  },
};

const wanted = process.argv.slice(2);
const server = await serve(port);
for (const name of wanted.length ? wanted : Object.keys(takes)) await takes[name]();
await stop(); await server.close(); process.exit(0);
