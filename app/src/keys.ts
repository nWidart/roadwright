// The keys that players can change. Arrows, numbered choices, Escape,
// the console and the usual undo and redo commands keep their jobs.
export const shortcuts = {
  look: { key: 'V', name: 'Look', group: 'tools' },
  road: { key: 'R', name: 'Road', group: 'tools' },
  build: { key: 'B', name: 'Build', group: 'tools' },
  junction: { key: 'J', name: 'Junction', group: 'tools' },
  bus: { key: 'Y', name: 'Buses', group: 'tools' },
  layout: { key: 'I', name: 'Layouts', group: 'tools' },
  bulldoze: { key: 'X', name: 'Bulldoze', group: 'tools' },
  tiles: { key: 'T', name: 'Map tiles', group: 'tools' },
  up: { key: 'W', name: 'Up', group: 'map' },
  left: { key: 'A', name: 'Left', group: 'map' },
  down: { key: 'S', name: 'Down', group: 'map' },
  right: { key: 'D', name: 'Right', group: 'map' },
  turnLeft: { key: ',', name: 'Rotate left', group: 'map' },
  turnRight: { key: '.', name: 'Rotate right', group: 'map' },
  grid: { key: 'G', name: 'Grid', group: 'roads' },
  parallel: { key: 'P', name: 'Parallel', group: 'roads' },
  upgrade: { key: 'U', name: 'Upgrade', group: 'roads' },
  addlane: { key: 'E', name: 'Add lane', group: 'roads' },
  reshape: { key: 'K', name: 'Reshape', group: 'roads' },
  curve: { key: 'C', name: 'Curve shape', group: 'roads' },
  snap: { key: 'N', name: 'Snap', group: 'roads' },
  flip: { key: 'F', name: 'Flip direction', group: 'roads' },
  slip: { key: 'L', name: 'Slip lane', group: 'roads' },
  hold: { key: 'H', name: 'Hold radius', group: 'roads' },
  smaller: { key: '[', name: 'Smaller radius', group: 'roads' },
  larger: { key: ']', name: 'Larger radius', group: 'roads' },
  raise: { key: 'PageUp', name: 'Raise road', group: 'roads' },
  lower: { key: 'PageDown', name: 'Lower road', group: 'roads' },
  pause: { key: 'Space', name: 'Pause or play', group: 'game' },
  mute: { key: 'M', name: 'Mute sound', group: 'game' },
  overlay: { key: 'O', name: 'Next overlay', group: 'game' },
  watch: { key: 'F2', name: 'Hide controls', group: 'game' },
  hints: { key: '?', name: 'Help', group: 'game' },
};
export type Action = keyof typeof shortcuts;
export const actions = Object.keys(shortcuts) as Action[];
export const defaults = Object.fromEntries(actions.map(action => [action, shortcuts[action].key])) as Record<Action, string>;

export function actionFor(keys: typeof defaults, key: string | undefined) {
  return actions.find(action => keys[action] === key);
}

function allowed(key: string) {
  return ['Space', 'PageUp', 'PageDown', 'F2'].includes(key) ||
    (key.length === 1 && key === key.toUpperCase() && /^[\p{L}0.,;'/=\[\]\\?-]$/u.test(key));
}

/** Use the character on this keyboard, except for the physical console key. */
export function shortcutKey(event: KeyboardEvent) {
  if (event.ctrlKey || event.metaKey || event.altKey || event.isComposing || event.code === 'Backquote') return;
  const key = event.key === ' ' ? 'Space' : event.key.length === 1 ? event.key.toUpperCase() : event.key;
  return allowed(key) ? key : undefined;
}

/** Validate the whole set together so that two actions can trade keys. */
export function readKeys(saved: string | null) {
  const keys = { ...defaults };
  try {
    const values = JSON.parse(saved ?? '{}');
    for (const action of actions) {
      const key = values[action] ?? defaults[action];
      if (typeof key !== 'string' || !allowed(key)) return { ...defaults };
      keys[action] = key;
    }
  } catch {
    return { ...defaults };
  }
  return new Set(Object.values(keys)).size === actions.length ? keys : { ...defaults };
}
