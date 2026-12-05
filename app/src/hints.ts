// The help line says how to use a tool only for its first few uses. After
// that it says only what is happening now, such as how to go on with a
// road being drawn. The uses are counted per tool in the browser, and the
// game works the same, with every hint, where it cannot keep them.

/** How many times a tool shows its hint. */
const SHOWN_FOR = 3;
const STORE = 'roadwright.hints';

let uses: Record<string, number> = load();

function load(): Record<string, number> {
  try {
    const kept: unknown = JSON.parse(localStorage.getItem(STORE) ?? '{}');
    // Only counts: anything else stored there is left behind.
    if (typeof kept !== 'object' || kept === null) return {};
    return Object.fromEntries(Object.entries(kept).filter(([, count]) => typeof count === 'number'));
  } catch {
    return {};
  }
}

function save() {
  try {
    localStorage.setItem(STORE, JSON.stringify(uses));
  } catch {
    // Kept for this visit only.
  }
}

/** Counts one more use of `tool`. */
export function used(tool: string) {
  if (!isNew(tool)) return;
  uses[tool] = (uses[tool] ?? 0) + 1;
  save();
}

/** Whether `tool` is still new enough to show its hint. */
export function isNew(tool: string): boolean {
  return (uses[tool] ?? 0) <= SHOWN_FOR;
}

/** Shows every hint again, as for a new player. */
export function resetHints() {
  uses = {};
  save();
}
