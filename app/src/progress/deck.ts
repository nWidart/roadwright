import { Sim } from '../pkg/sim_wasm.js';
import { type Model } from '../map/buildings';
import { find } from '../dom';
import { desktop } from '../desktop';
import { setDeckCount } from '../tools/strip';
import { chosen, choices, type Tool } from '../tools/choices';

/** What the Build button says, and the game says, with the deck used up. */
export const DECK_EMPTY = 'None left in your building deck. Level up to unlock more.';

export function setupDeck(
  sim: Sim, catalogue: Model[], modelIconUrls: string[], scenarioName: string | undefined,
  activeTool: () => Tool, selectDeckBuilding: (model: number) => void,
) {
  const buildBadge = find('#build-badge');
  const buildButton = find<HTMLButtonElement>('[data-tool="build"]');

  const deckTray = find('#deck-tray');
  const PLACEMENT_HINTS = ['Any dry land', 'Striped green soil', 'Near mountain', 'Near water'];
  let lastDeckLayoutKey = '';

  const levelUpModal = find<HTMLDialogElement>('#level-up-modal');
  const luTitle = find('#lu-title');
  const luRewards = find('#lu-rewards');
  const luBuildingsWrap = find('#lu-buildings-wrap');
  const luBuildings = find('#lu-buildings');
  const luUnlocksWrap = find('#lu-unlocks-wrap');
  const luUnlocks = find('#lu-unlocks');
  const luContinue = find<HTMLButtonElement>('#lu-continue');
  luContinue.addEventListener('click', () => levelUpModal.close());

  /** How many buildings are left in the deck to place, or null when there is
   *  no deck (free build). */
  function deckLeft(): number | null {
    return sim.deck_enabled() ? sim.deck_counts().reduce((sum, count) => sum + count, 0) : null;
  }

  function showDeck() {
    const tool = activeTool();
    const enabled = sim.deck_enabled();
    const counts = enabled ? sim.deck_counts() : null;
    // The Build button counts what is left to place.
    const left = counts && counts.reduce((sum, count) => sum + count, 0);
    buildBadge.hidden = !left;
    buildBadge.textContent = String(left ?? 0);
    buildButton.dataset.stat = left === null ? '' : left === 0 ? DECK_EMPTY : `${left} to place`;
    for (const input of choices('model')) {
      const idx = Number(input.value);
      setDeckCount(input.parentElement!, counts ? counts[idx] ?? 0 : null);
    }
    // Keep the remaining buildings close to the Build tool.
    const activeModel = tool === 'build' ? chosen('model') : -1;
    const remaining: { idx: number; count: number }[] = [];
    if (counts) {
      for (let i = 0; i < counts.length; i++) {
        if (counts[i] > 0) remaining.push({ idx: i, count: counts[i] });
      }
    }
    const trayTool = tool === 'build' || (!desktop.matches && (tool === 'look' || tool === 'bulldoze'));
    const hidden = !enabled || remaining.length === 0 || !trayTool;
    deckTray.hidden = hidden;
    if (hidden) {
      lastDeckLayoutKey = '';
      return;
    }
    // Only rebuild the DOM when the actual remaining building counts change;
    // rebuilding on every frame destroys buttons mid-hover and swallows clicks.
    const layoutKey = remaining.map((r) => `${r.idx}:${r.count}`).join(',');
    if (layoutKey === lastDeckLayoutKey) {
      for (const btn of deckTray.querySelectorAll<HTMLButtonElement>('.deck-card')) {
        btn.setAttribute('aria-pressed', String(Number(btn.dataset.model) === activeModel));
      }
      return;
    }
    lastDeckLayoutKey = layoutKey;
    const cards = remaining.map(({ idx, count }) => {
      const model = catalogue[idx];
      const btn = document.createElement('button');
      btn.type = 'button';
      btn.className = 'deck-card';
      btn.dataset.model = String(idx);
      if (count > 1) btn.dataset.stacked = 'true';
      btn.setAttribute('aria-pressed', String(idx === activeModel));
      btn.title = `${model.name} (${PLACEMENT_HINTS[model.placement] ?? 'Dry land'}) — click to place`;
      const iconWrap = document.createElement('span');
      iconWrap.className = 'dc-icon';
      if (modelIconUrls[idx]) {
        const img = document.createElement('img');
        img.src = modelIconUrls[idx];
        img.alt = '';
        img.draggable = false;
        iconWrap.append(img);
      }
      const meta = document.createElement('span');
      meta.className = 'dc-meta';
      const name = document.createElement('span');
      name.className = 'dc-name';
      name.textContent = model.name;
      const hint = document.createElement('span');
      hint.className = 'dc-hint';
      hint.dataset.place = String(model.placement);
      hint.textContent = PLACEMENT_HINTS[model.placement] ?? 'Dry land';
      meta.append(name, hint);
      const badge = document.createElement('span');
      badge.className = 'dc-count';
      badge.textContent = `×${count}`;
      btn.append(iconWrap, meta, badge);
      btn.addEventListener('click', () => selectDeckBuilding(idx));
      return btn;
    });
    deckTray.replaceChildren(...cards);
  }

  function showLevelUpPopup(level: number, money: number, tileTokens: number) {
    const lvl = Math.round(level);
    find('#level-up-modal .lu-kicker').textContent = scenarioName && lvl === 2 ? `${scenarioName} complete` : 'Level Up!';
    luTitle.textContent = `City Level ${lvl}`;
    luRewards.replaceChildren();
    if (money > 0) {
      const pill = document.createElement('span');
      pill.className = 'lu-pill';
      pill.textContent = `+$${Math.round(money).toLocaleString()}`;
      luRewards.append(pill);
    }
    if (tileTokens > 0) {
      const pill = document.createElement('span');
      pill.className = 'lu-pill tile-pill';
      const n = Math.round(tileTokens);
      pill.textContent = `+${n} Map Tile${n > 1 ? 's' : ''}`;
      luRewards.append(pill);
    }
    const batch = Sim.level_building_batch(lvl);
    luBuildings.replaceChildren();
    for (let i = 0; i + 1 < batch.length; i += 2) {
      const modelIdx = batch[i];
      const count = batch[i + 1];
      const model = catalogue[modelIdx];
      if (!model) continue;
      const card = document.createElement('div');
      card.className = 'lu-bcard';
      const iconWrap = document.createElement('span');
      iconWrap.className = 'lu-icon';
      if (modelIconUrls[modelIdx]) {
        const img = document.createElement('img');
        img.src = modelIconUrls[modelIdx];
        img.alt = '';
        img.draggable = false;
        iconWrap.append(img);
      }
      const text = document.createElement('div');
      const title = document.createElement('strong');
      title.textContent = `${model.name} ×${count}`;
      const sub = document.createElement('small');
      sub.textContent = PLACEMENT_HINTS[model.placement] ?? 'Dry land';
      text.append(title, sub);
      card.append(iconWrap, text);
      luBuildings.append(card);
    }
    luBuildingsWrap.hidden = batch.length === 0;

    const unlocks = Sim.level_unlock_labels(lvl);
    luUnlocks.replaceChildren();
    for (const label of unlocks) {
      const li = document.createElement('li');
      li.textContent = label;
      luUnlocks.append(li);
    }
    luUnlocksWrap.hidden = unlocks.length === 0;
    if (!levelUpModal.open) levelUpModal.showModal();
  }

  return { showDeck, deckLeft, levelUpModal, showLevelUpPopup };
}
