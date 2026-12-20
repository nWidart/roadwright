const slides = [...document.querySelectorAll('figure')];
const controls = document.querySelector('.gallery-controls');
const [previous, next] = controls.querySelectorAll('button');
let current = 0;

function show(index) {
  current = (index + slides.length) % slides.length;
  slides.forEach((slide, i) => { slide.hidden = i !== current; });
  controls.querySelector('span').textContent = `${current + 1} / ${slides.length}`;
}

previous.onclick = () => show(current - 1);
next.onclick = () => show(current + 1);
document.addEventListener('keydown', event => {
  if (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return;
  if (event.key === 'ArrowLeft') previous.click();
  if (event.key === 'ArrowRight') next.click();
});
show(0);
controls.hidden = false;
