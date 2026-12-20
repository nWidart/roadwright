const filters = document.querySelector('.switch');
const links = [...filters.querySelectorAll('a')];
const notes = document.querySelectorAll('article');

function filter() {
  const active = links.find(link => link.hash === location.hash) ?? links[0];
  for (const link of links) {
    if (link === active) link.setAttribute('aria-current', 'true');
    else link.removeAttribute('aria-current');
  }
  for (const note of notes) {
    note.hidden = active.hash !== '#all' && active.hash !== '#' + note.dataset.platform;
  }
}

window.addEventListener('hashchange', filter);
filter();
filters.hidden = false;
