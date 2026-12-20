import { html, nothing } from 'lit-html';
import { repeat } from 'lit-html/directives/repeat.js';
import type { MissionCard } from '../panel-types';
import { renderPanel } from '../panel';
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
  const touch = matchMedia('(pointer: coarse)');
  const PLACEMENT_HINTS = ['Any dry land', 'Striped green soil', 'Near mountain', 'Near water'];
  let shownModel = -1;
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
    const counts = sim.deck_enabled() ? sim.deck_counts() : null;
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
    const extra = !desktop.matches && !touch.matches && (tool === 'look' || tool === 'bulldoze');
    deckTray.hidden = (tool !== 'build' && !extra) || !left;
    if (!counts || deckTray.hidden) {
      shownModel = -1;
      lastDeckLayoutKey = '';
      return;
    }
    const layoutKey = counts.join(',');
    if (layoutKey === lastDeckLayoutKey && shownModel === activeModel) return;
    lastDeckLayoutKey = layoutKey;
    const remaining = [];
    for (let i = 0; i < counts.length; i++) {
      if (counts[i] > 0) remaining.push(i);
    }
    // Keep each button, including its focus, when placement or undo changes a count.
    renderPanel(deckTray, html`${repeat(remaining, idx => idx, idx => {
      const model = catalogue[idx];
      const hint = placementHint(model);
      return html`<button type="button" class="deck-card" data-model=${idx} aria-pressed=${idx === activeModel}
          title=${`${model.name} (${hint}) — click to place`} @click=${() => selectDeckBuilding(idx)}>
        <span class="dc-icon">${icon(idx)}</span>
        <span class="dc-meta"><span class="dc-name">${model.name}</span><span class="dc-hint">${hint}</span></span>
        <span class="dc-count">×${counts[idx]}</span>
      </button>`;
    })}`);
    if (activeModel !== shownModel) {
      deckTray.querySelector('[aria-pressed=true]')?.scrollIntoView({ block: 'nearest', inline: 'nearest' });
      shownModel = activeModel;
    }
  }

  function icon(idx: number) {
    return modelIconUrls[idx] ? html`<img src=${modelIconUrls[idx]} alt="" draggable="false">` : nothing;
  }

  function placementHint(model: Model) {
    return PLACEMENT_HINTS[model.placement] ?? 'Dry land';
  }

  function showLevelUpPopup(level: number, money: number, tileTokens: number, unlocks: string[], useTool: (name: string) => void, expand: () => void) {
    const lvl = Math.round(level);
    find('#level-up-modal .lu-kicker').textContent = scenarioName && lvl === 2 ? `${scenarioName} complete` : 'Level Up!';
    luTitle.textContent = `City Level ${lvl}`;
    const tiles = Math.round(tileTokens);
    const canExpand = tiles > 0 && sim.tile_info()[0];
    const planTown = canExpand && lvl >= 2 && !scenarioName && JSON.parse(sim.area_report()).plan;
    const { challenge } = JSON.parse(sim.mission_card()) as MissionCard;
    const open = (action: () => void) => () => {
      levelUpModal.close();
      action();
    };
    renderPanel(luRewards, html`
      ${money > 0 ? html`<span class="lu-pill">+$${Math.round(money).toLocaleString()}</span>` : nothing}
      ${canExpand ? html`<button class="lu-pill" @click=${open(expand)}>Expand map · ${tiles} token${tiles === 1 ? '' : 's'}</button>` : nothing}
      ${planTown ? html`<button @click=${open(() => find('#open-areas').click())}>Plan a second town</button>` : nothing}
      <button @click=${open(() => find('#town-goals').click())}>
        Level ${lvl} goals · ${challenge?.goal ?? 'Place the new buildings'}
      </button>
    `);
    const batch = Sim.level_building_batch(lvl);
    const buildings = [];
    for (let i = 0; i + 1 < batch.length; i += 2) {
      const idx = batch[i];
      const model = catalogue[idx];
      if (!model) continue;
      const place = open(() => selectDeckBuilding(idx));
      buildings.push(html`<button class="lu-bcard" @click=${place}>
        <span class="lu-icon">${icon(idx)}</span>
        <div><strong>${model.name} ×${batch[i + 1]}</strong><small>Place · ${placementHint(model)}</small></div>
      </button>`);
    }
    renderPanel(luBuildings, html`${buildings}`);
    luBuildingsWrap.hidden = buildings.length === 0;
    renderPanel(luUnlocks, html`${unlocks.map(label => html`<li>${lvl === 2
      ? html`<button @click=${open(() => useTool(label))}>${label}</button>`
      : label}</li>`)}`);
    luUnlocksWrap.hidden = unlocks.length === 0;
    if (!levelUpModal.open) levelUpModal.showModal();
  }

  return { showDeck, deckLeft, levelUpModal, showLevelUpPopup };
}
