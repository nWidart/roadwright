// Old Continue links, tab-local sandboxes and sign-in callbacks need the
// original browser storage. Shared maps can open directly on the new host.
const params = new URLSearchParams(location.search);
if (params.has('play') || params.has('sandbox') || params.has('code')) {
  location.replace('./previous/' + location.search);
} else if (params.has('map') || params.has('seed') || params.has('scenario')) {
  const target = new URL(document.querySelector('.play').href);
  for (const key of ['map', 'seed', 'scenario', 'new', 'simple']) {
    if (params.has(key)) target.searchParams.set(key, params.get(key));
  }
  location.replace(target);
}
