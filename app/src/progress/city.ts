import { Graphics } from 'pixi.js';
import { suggestStreet } from './street';
import { choices, choose } from '../tools/choices';
import { binding } from '../settings';
import { announce, find } from '../dom';
import { tip } from '../desktop';
import { play } from '../sound';
import type { TownMap } from '../map/scene';
import type { Editor } from '../tools/editor';
import { sandbox } from '../towns/keep';
import type { scenario } from '../towns/scenarios';
import type { Pay } from './pay';
import { MissionCard } from './mission';
import { setupLand } from './land';
import { TileLayer } from './tiles';
import { setupProgress } from './card';
import { unlockNames } from './unlocks';
import type { Junction } from '../map/lost-time';

export function setupCity(
  town: TownMap, currentScenario: ReturnType<typeof scenario>, editor: Editor, pay: Pay, reviewTraffic: () => void,
) {
  const { sim, scene, view: { centreOn }, catalogue } = town;
  const { map, preview, bounds, plots } = scene;
  const { setTool, selectDeckBuilding, showPreview, pickers, report, inspection } = editor;
  const { openBuilding, openResident } = inspection;
  const { showDeck, showLevelUpPopup } = editor.deck;
  const tilesButton = find<HTMLButtonElement>('#tiles-button');
  const tilesBadge = find('#tiles-badge');

  // Large map tile boundaries & interactive "+" unlock pins.
  const tileLayer = new TileLayer(sim, find('#tile-pins'), (tx, ty) => {
    if (land) land.inspect([tx, ty]);
    else landChanged(sim.unlock_tile(tx, ty));
  });
  const land = sim.generated_play() ? setupLand(sim, tileLayer, centreOn, landChanged) : null;

  function landChanged(ok: boolean) {
    if (ok) {
      play('unlock');
      announce(land ? 'Map updated.' : 'Map tile unlocked!');
      if (land) editor.showHistory();
      tileLayer.draw();
      showTilesBadge();
      showPreview();
    } else {
      play('refused');
      announce(land ? 'Tile unavailable. Scout the map again.' : 'No tile unlock tokens left. Clear the current City Level to earn one.');
    }
  }
  map.addChildAt(tileLayer.layer, map.getChildIndex(preview));
  tileLayer.draw();

  function showTilesBadge() {
    const info = tileLayer.info();
    tilesButton.hidden = !info.enabled;
    tilesBadge.hidden = info.tokens <= 0;
    tilesBadge.textContent = String(info.tokens);
  }
  showTilesBadge();

  tilesButton.addEventListener('click', () => {
    const next = !tileLayer.isOpen();
    tileLayer.setOpen(next);
    tilesButton.setAttribute('aria-pressed', String(next));
    play('choose');
    if (next && sandbox) return announce('All map tiles are open in the sandbox.');
    if (next && land) {
      const info = tileLayer.info();
      town.view.showTiles(info.originX, info.originY, info.size);
      land.offerRelief();
      return announce('Choose a green + to scout land and check building sites.');
    }
    announce(next ? 'Map tile view on: click a green + tile to unlock it' : 'Map tile view off');
  });

  function expand() {
    setTool('look');
    inspection.clearSelection();
    const toggle = find('#mission-toggle');
    if (toggle.ariaExpanded === 'true') toggle.click();
    if (!tileLayer.isOpen()) tilesButton.click();
    tilesButton.focus();
    const info = tileLayer.info();
    if (info.enabled && !land) town.view.showTiles(info.originX, info.originY, info.size);
  }

  function showAccess() {
    setTool('look');
    find<HTMLInputElement>('input[name=overlay][value=access]').click();
  }

  function showCommute() {
    const worker = sim.generated_play() ? missionCard.journey?.worker : sim.block_commuter();
    if (!worker) return showAccess();
    setTool('look');
    openResident(worker);
  }

  function useUnlock(name: string) {
    for (const tool of ['road', 'layout'] as const) {
      const picker = pickers[tool];
      if (!picker) continue;
      const items = choices(picker.items);
      const index = items.findIndex(item => item.parentElement?.dataset.name === name);
      if (index < 0) continue;
      setTool(tool);
      if (picker.tabs && picker.groupOf) choose(picker.tabs, { index: picker.groupOf(Number(items[index].value)) });
      choose(picker.items, { index });
      return;
    }
  }

  let sketch: Graphics | undefined;
  let sketchEdit = -1;
  function previewStreet() {
    if (sketch) {
      sketch.destroy();
      sketch = undefined;
      return '';
    }
    const street = suggestStreet(sim);
    if (!street) {
      announce('No preview here. Try a two-way road near striped soil.');
      return '';
    }
    const { x, y, cost } = street;
    useUnlock('Street');
    sketch = map.addChildAt(new Graphics(), map.getChildIndex(preview));
    sketchEdit = sim.edit_revision();
    for (let at = -175; at < 175; at += 20) {
      sketch.moveTo(x + at, y).lineTo(x + Math.min(at + 12, 175), y);
    }
    sketch.stroke({ width: 7, color: 0x174354, alpha: 0.8 });
    for (const end of [x - 175, x + 175]) {
      sketch.circle(end, y, 9).fill(0xffffff).stroke({ width: 3, color: 0x174354 });
    }
    town.view.showStreet([[x - 175, y], [x + 175, y]]);
    return `350 m · $${cost} · Hide preview`;
  }

  function guidePlayer(worstJunctions: Junction[]) {
    if (!sim.deck_enabled() || sim.city_level() !== 1 || inspection.inspecting || inspection.moving) return tip();
    if (sim.generated_play()) return tip();
    const blocked = missionCard.blocked;
    if (currentScenario) {
      if (!missionCard.needsBlocks) return tip();
      // A building can lose its route after its first trip. The waiting
      // list alone no longer includes it, so check the live access layer.
      const disconnected = sim.building_effects().some((value, i) => i % 3 === 0 && value > 0);
      if (disconnected) return tip(currentScenario.tip, () => setTool('road'));
      if (currentScenario.id === 'river') return tip('Route open. Run the clock. Only arrivals at work count.', showAccess);
      return tip('Route open. Let the clock run for trips to finish. Check trip access.', showAccess);
    }
    if (blocked) return tip('No route. Inspect the blocked trip and check one-way arrows.', () => openBuilding(...blocked));
    if (bounds().left === Infinity) return tip(`Draw a two-way street. Click each end, then press ${binding('stepBack')}.`, () => setTool('road'));
    const all = plots();
    const home = all.find(b => b.model === 0);
    if (!home) return tip('Place a home beside the street.', () => selectDeckBuilding(0));
    if (!all.some(b => catalogue[b.model].kind !== 0)) return tip('Add a shop so residents can work and visit.', () => selectDeckBuilding(3));
    if (all.some(b => b.model === 3) && !all.some(b => b.model === 9)) {
      return tip('Place a farm on striped soil. Trucks need a route to the shops.', () => selectDeckBuilding(9));
    }
    if (missionCard.needsBlocks) {
      if (sim.block_commuter()) return tip('Let the clock run. Follow a worker across the junction.', showCommute);
      return tip('Build a side street between homes and jobs. Let a worker drive across the junction.', () => setTool('road'));
    }
    if (worstJunctions.length) {
      const worst = worstJunctions[0];
      return tip('Find the busiest delay. Try a second route.', () => centreOn(worst.x, worst.y));
    }
    const [id, name] = sim.first_resident().split('|');
    if (!name) return tip('Waiting for people to move in. Inspect this home.', () => openBuilding(home.x, home.y, true));
    tip(`Meet ${name}. Follow their first trip.`, () => {
      setTool('look');
      openResident(id);
    });
  }

  const missionCard = new MissionCard(sim, {
    expand, reviewTraffic, previewStreet,
    emptyMap: () => bounds().left === Infinity,
    models: () => new Set(plots().map(b => b.model)),
    road: () => useUnlock('Street'),
    place: selectDeckBuilding,
    goTo: (x, y) => centreOn(x, y),
    building: openBuilding,
    showCommute,
    followWorker: id => {
      setTool('look');
      openResident(id);
      inspection.setFollowing(true);
    },
    openUnplaced: () => {
      const counts = sim.deck_counts();
      const first = counts.findIndex((c) => c > 0);
      if (first >= 0) selectDeckBuilding(first);
    },
    onLevelUp: (level, money, tileTokens, buildingsAdded) => {
      play('unlock');
      const parts = [`City Level ${Math.round(level)}!`];
      if (money > 0) parts.push(`+$${Math.round(money).toLocaleString()}`);
      if (tileTokens > 0) parts.push(`+${Math.round(tileTokens)} map tile`);
      if (buildingsAdded > 0) parts.push(`+${Math.round(buildingsAdded)} buildings`);
      announce(parts.join(' · '));
      showDeck();
      showTilesBadge();
      tileLayer.draw();
      pay.refresh();
      pay.putAway();
      showLevelUpPopup(level, money, tileTokens, unlockNames(sim, level), useUnlock, expand);
    },
  });

  const showProgress = setupProgress(sim, missionCard, pickers, report);

  function placeTiles() {
    tileLayer.place((wx, wy) => {
      const pt = map.toGlobal({ x: wx, y: wy });
      return [pt.x, pt.y];
    });
  }

  function refresh(worstJunctions: Junction[]) {
    if (sketch && sketchEdit !== sim.edit_revision()) previewStreet();
    missionCard.refresh();
    guidePlayer(worstJunctions);
    showProgress();
    showDeck();
    showTilesBadge();
    tileLayer.draw();
  }

  showDeck();
  showProgress();
  return { placeTiles, refresh, expand };
}
