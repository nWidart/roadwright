export type Tool = 'look' | 'road' | 'build' | 'junction' | 'layout' | 'bus' | 'copy' | 'bulldoze' | 'clear';
/** How the road tool draws: one road, a block of streets, a road beside
 *  one that is there, roads that are there changed to the kind chosen, or
 *  a lane added or reserved along a road. */
export type RoadMode = 'road' | 'grid' | 'parallel' | 'upgrade' | 'buslane' | 'addlane' | 'reshape';

/** The choices of a group of radio buttons. */
export function choices(name: string): HTMLInputElement[] {
  return [...document.querySelectorAll<HTMLInputElement>(`input[name="${name}"]`)];
}

/** The value of the choice made in a group of radio buttons. */
export function chosen(name: string): number {
  return Number(checked(name).value);
}

/** The choice made in a group of radio buttons. */
export function checked(name: string): HTMLInputElement {
  return choices(name).find((choice) => choice.checked)!;
}

export function roadMode(): RoadMode {
  return checked('road-mode').value as RoadMode;
}

/** Makes the choice `steps` after the one made, or the one at `index`. */
export function choose(name: string, pick: { steps: number } | { index: number }) {
  const all = choices(name);
  const index =
    'index' in pick ? pick.index : all.findIndex((choice) => choice.checked) + pick.steps;
  const choice = all[index];
  if (!choice || choice.checked || choice.disabled) return;
  choice.checked = true;
  choice.dispatchEvent(new Event('change', { bubbles: true }));
}

/** The options of a tool in two lines: tabs for its groups, and the things
 *  in the group chosen. Each is a group of radio buttons, by name. `parts`
 *  are what the strip shows while the tool is in hand. `last` holds the
 *  thing last chosen in each group. */
export interface Picker {
  /** The radio buttons of its groups, or none for a picker of one group. */
  tabs?: string;
  items: string;
  /** The group of each thing, by its value; or none for a picker of one
   *  group. */
  groupOf?: (item: number) => number;
  /** The City Level each thing unlocks at, by its value; or none for a
   *  picker whose things can all be had from the start. */
  unlocksAt?: (item: number) => number;
  parts: HTMLElement[];
  last: string[];
}

/** The group of a thing of `picker`, by its value. */
const groupOf = (picker: Picker, item: number) => picker.groupOf?.(item) ?? 0;

/** The group chosen: the first, for a picker with no tabs. */
export function groupChosen(picker: Picker): number {
  return picker.tabs ? chosen(picker.tabs) : 0;
}

/** The things in a group, in the order of their keys. */
export function itemsOfGroup(picker: Picker, group = groupChosen(picker)): HTMLInputElement[] {
  return choices(picker.items).filter((item) => groupOf(picker, Number(item.value)) === group);
}

/** Shows the things in the group chosen, and chooses the one of them that
 *  was last chosen. */
export function showGroup(picker: Picker) {
  const group = groupChosen(picker);
  for (const item of choices(picker.items)) {
    item.parentElement!.hidden = groupOf(picker, Number(item.value)) !== group;
  }
  const items = itemsOfGroup(picker).filter((item) => !item.disabled);
  const last = items.find((item) => item.value === picker.last[group]) ?? items[0];
  if (last) last.checked = true;
}

/** Chooses the next group that is unlocked, or the next choice of a picker
 *  with no tabs. */
export function nextGroup(picker: Picker) {
  if (!picker.tabs) {
    const items = choices(picker.items);
    return choose(picker.items, { index: (items.findIndex((item) => item.checked) + 1) % items.length });
  }
  const tabs = choices(picker.tabs);
  const at = tabs.findIndex((tab) => tab.checked);
  const next = [...tabs.slice(at + 1), ...tabs.slice(0, at)].find((tab) => !tab.disabled);
  if (next) choose(picker.tabs, { index: tabs.indexOf(next) });
}
