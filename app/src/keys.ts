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
  turnLeft: { key: 'Q', name: 'Rotate left', group: 'map' },
  turnRight: { key: 'E', name: 'Rotate right', group: 'map' },
  grid: { key: 'G', name: 'Grid', group: 'roads' },
  parallel: { key: 'P', name: 'Parallel', group: 'roads' },
  upgrade: { key: 'U', name: 'Upgrade', group: 'roads' },
  addlane: { key: "'", name: 'Add lane', group: 'roads' },
  buslane: { key: ';', name: 'Bus lane', group: 'roads' },
  reshape: { key: 'K', name: 'Reshape', group: 'roads' },
  curve: { key: 'C', name: 'Curve shape', group: 'roads' },
  snap: { key: 'N', name: 'Snap', group: 'roads' },
  flip: { key: 'F', name: 'Flip direction', group: 'roads' },
  slip: { key: 'L', name: 'Slip lane', group: 'roads' },
  hold: { key: 'H', name: 'Hold radius', group: 'roads' },
  smaller: { key: '[', name: 'Smaller radius / rotate layout left', group: 'roads' },
  larger: { key: ']', name: 'Larger radius / rotate layout right', group: 'roads' },
  raise: { key: 'PageUp', name: 'Raise road', group: 'roads' },
  lower: { key: 'PageDown', name: 'Lower road', group: 'roads' },
  pause: { key: 'Space', name: 'Pause or play', group: 'game' },
  mute: { key: 'M', name: 'Mute sound', group: 'game' },
  overlay: { key: 'O', name: 'Next overlay', group: 'game' },
  watch: { key: 'F2', name: 'Hide controls', group: 'game' },
  hints: { key: '?', name: 'Help', group: 'game' },
  turnLeftAlt: { key: ',', name: 'Rotate left (alternate)', group: 'map' },
  turnRightAlt: { key: '.', name: 'Rotate right (alternate)', group: 'map' },
  stepBack: { key: 'Escape', name: 'Step back', group: 'edit' },
  undo: { key: 'Mod+Z', name: 'Undo', group: 'edit' },
  redo: { key: 'Mod+Y', name: 'Redo', group: 'edit' },
  redoAlt: { key: 'Mod+Shift+Z', name: 'Redo (alternate)', group: 'edit' },
  copy: { key: 'Mod+C', name: 'Copy area', group: 'edit' },
  cut: { key: 'Mod+X', name: 'Cut area', group: 'edit' },
  paste: { key: 'Mod+V', name: 'Paste area', group: 'edit' },
  straight: { key: 'Shift', name: 'Straight / fine steps / fast pan', group: 'edit' },
  unsnap: { key: 'Alt', name: 'Hold to invert snap', group: 'edit' },
  console: { key: 'Backquote', name: 'Console', group: 'edit' },
  cursorUp: { key: 'ArrowUp', name: 'Up', group: 'cursor' },
  cursorLeft: { key: 'ArrowLeft', name: 'Left', group: 'cursor' },
  cursorDown: { key: 'ArrowDown', name: 'Down', group: 'cursor' },
  cursorRight: { key: 'ArrowRight', name: 'Right', group: 'cursor' },
  confirm: { key: 'Enter', name: 'Use tool', group: 'cursor' },
  zoomIn: { key: '=', name: 'Zoom in', group: 'cursor' },
  zoomOut: { key: '-', name: 'Zoom out', group: 'cursor' },
  pick1: { key: '1', name: 'Option 1', group: 'pick' },
  pick2: { key: '2', name: 'Option 2', group: 'pick' },
  pick3: { key: '3', name: 'Option 3', group: 'pick' },
  pick4: { key: '4', name: 'Option 4', group: 'pick' },
  pick5: { key: '5', name: 'Option 5', group: 'pick' },
  pick6: { key: '6', name: 'Option 6', group: 'pick' },
  pick7: { key: '7', name: 'Option 7', group: 'pick' },
  pick8: { key: '8', name: 'Option 8', group: 'pick' },
  pick9: { key: '9', name: 'Option 9', group: 'pick' },
  pick10: { key: '0', name: 'Option 10', group: 'pick' },
};
export type Action = keyof typeof shortcuts;
export const actions = Object.keys(shortcuts) as Action[];
export const defaults = Object.fromEntries(actions.map(action => [action, shortcuts[action].key])) as Record<Action, string>;
export const options = actions.filter(action => shortcuts[action].group === 'pick');

/** The default key of the option at `index`, counted from 0: 1 to 9, then
 *  0 for the tenth. None past the last. */
export function pickKey(index: number): string | undefined {
  const pick = options[index];
  return pick && shortcuts[pick].key;
}

export function actionFor(keys: typeof defaults, key: string | undefined) {
  return key ? actions.find(action => keys[action] === key) : undefined;
}

function allowed(key: string) {
  return ['Space', 'PageUp', 'PageDown', 'Escape', 'Backquote', 'Enter', 'Shift', 'Alt',
    'ArrowUp', 'ArrowDown', 'ArrowLeft', 'ArrowRight', 'Home', 'End', 'Insert'].includes(key) ||
    /^F[1-9]$/.test(key) && key !== 'F5' ||
    /^(Mod\+(Shift\+)?)?[\p{Lu}\p{Lo}0-9.,;'/=\[\]\\?-]$/u.test(key);
}

/** Ctrl and Command share the same bindings across platforms. The key
 *  left of 1 can have a different character on each keyboard layout. */
export function shortcutKey(event: KeyboardEvent) {
  if (event.isComposing || (event.altKey && event.key !== 'Alt')) return;
  let key = event.key;
  if (event.code === 'Backquote') key = 'Backquote';
  else if (key === ' ') key = 'Space';
  else if (key === '+') key = '=';
  else if (key.length === 1) key = key.toUpperCase();
  if (event.ctrlKey || event.metaKey) key = (event.shiftKey ? 'Mod+Shift+' : 'Mod+') + key;
  return allowed(key) ? key : undefined;
}

export function keyLabel(key: string) {
  const mac = /Mac|iPhone|iPad/.test(navigator.platform);
  return key.replace('Mod+', mac ? '⌘' : 'Ctrl+').replace('Shift+', mac ? '⇧' : 'Shift+')
    .replace('Escape', 'Esc').replace('Backquote', '`');
}

export function ariaKeys(keys: string[]) {
  return keys.flatMap(key => key.startsWith('Mod+') ?
    [key.replace('Mod+', 'Control+'), key.replace('Mod+', 'Meta+')] :
    [key === '?' ? 'Shift+?' : key === 'Backquote' ? '`' : key]).join(' ');
}

/** Validate the whole set together so that two actions can trade keys. */
export function readKeys(saved: string | null) {
  const keys = { ...defaults };
  try {
    const values = JSON.parse(saved ?? '{}');
    if (!values || typeof values !== 'object' || Array.isArray(values)) return keys;
    // Older versions saved every default alongside the player's changes.
    // Keep custom keys first, then assign the new defaults still available.
    if (!('turnLeftAlt' in values)) {
      const prior = { ...defaults, turnLeft: ',', turnRight: '.', addlane: 'E' };
      for (const action of ['turnLeft', 'turnRight', 'addlane'] as const) {
        if (values[action] === prior[action]) delete values[action];
      }
      const taken = new Set(Object.values(values));
      for (const action of ['turnLeft', 'turnRight', 'addlane', 'turnLeftAlt', 'turnRightAlt', 'zoomIn', 'zoomOut'] as const) {
        if (action in values) continue;
        const key = [defaults[action], prior[action], 'F3', 'F4', 'F6', 'F7', 'F8'].find(k => !taken.has(k));
        if (key) { values[action] = key; taken.add(key); }
      }
    }
    // Keep an explicit remap. Move the old default away from Undo if free.
    if (!('buslane' in values) && values.addlane === 'Z' && !Object.values(values).includes(defaults.addlane)) {
      values.addlane = defaults.addlane;
    }
    // A player may already use the key of an action added since they
    // saved. Reserve their bindings first, and give the new action a free key.
    for (const added of ['buslane', 'pick10'] as const) {
      if (added in values || !Object.values(values).includes(defaults[added])) continue;
      const taken = new Set(actions.filter(a => a !== added).map(a => values[a] ?? defaults[a]));
      values[added] = ['F3', 'F4', 'F6', 'F7', 'F8', ...Object.values(defaults)].find(key => !taken.has(key));
    }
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
