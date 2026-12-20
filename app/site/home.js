import './links.js';
import { between, camera, unit, views } from './art/camera.js';
import { drawTown } from './art/town.js';

const scene = document.querySelector('.scene');
const controls = scene.querySelector('.dock');
const pause = controls.querySelector('.pause');
const buttons = controls.querySelectorAll('.switch button');
const title = scene.querySelector('h1'), description = scene.querySelector('p');
const copy = {
  Region: [title.innerHTML, description.textContent],
  Street: ['It starts<br> <em>here.</em>', 'A home, a job and a stretch of road. Watch the first car pull out.'],
  Junction: ['Skip the<br> <em>queue.</em>', 'You built a bypass. Will the locals leave their usual route to take it?'],
};
const motion = matchMedia('(prefers-reduced-motion: reduce)');
let paused = motion.matches, visible = true;
let view = views.Region, destination = 'Region', flight;
let frame, last = 0, time = 0, traffic;

function draw() {
  const lens = camera(view, scene.clientWidth, scene.clientHeight);
  traffic = drawTown(lens);
  traffic(time);
  if (!flight) scene.dataset.view = destination;
}

function schedule() {
  if (traffic && !frame && visible && !document.hidden && (flight || !paused)) frame = requestAnimationFrame(tick);
}

function tick(now) {
  frame = undefined;
  if (!visible || document.hidden) return;
  if (now - last >= 32) {
    if (!paused) time += Math.min(.1, (now - last) / 1000);
    last = now;
    if (flight) {
      const t = unit((now - flight.start) / 1050);
      if (t === 1) settle();
      else {
        view = between(flight.from, views[destination], t);
        draw();
      }
    } else if (!paused) {
      traffic(time);
    }
  }
  schedule();
}

function settle() {
  flight = undefined;
  view = views[destination];
  draw();
}

function select(name) {
  if (name === destination) return;
  destination = name;
  buttons.forEach(button => button.setAttribute('aria-pressed', String(button.textContent === name)));
  [title.innerHTML, description.textContent] = copy[name];
  if (motion.matches) return settle();
  flight = { from: view, start: performance.now() };
  schedule();
}

function pauseTraffic(stop) {
  paused = stop;
  pause.setAttribute('aria-label', paused ? 'Resume traffic' : 'Pause traffic');
  pause.querySelector('path').setAttribute('d', paused ? 'M5 2L18 10 5 18Z' : 'M4 3h4v14H4ZM12 3h4v14h-4Z');
  schedule();
}

buttons.forEach(button => { button.onclick = () => select(button.textContent); });
pause.onclick = () => pauseTraffic(!paused);
motion.onchange = () => {
  if (motion.matches && flight) settle();
  pauseTraffic(motion.matches);
};
document.addEventListener('visibilitychange', schedule);
new IntersectionObserver(([entry]) => {
  visible = entry.isIntersecting;
  schedule();
}).observe(scene);
new ResizeObserver(() => {
  draw();
  controls.hidden = false;
  schedule();
}).observe(scene);
pauseTraffic(paused);
