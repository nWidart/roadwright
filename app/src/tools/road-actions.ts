import { button, element, find, setText } from '../dom';
import { lane_width } from '../pkg/sim_wasm.js';
import { priced } from '../progress/pay';
import { REFUSED } from '../theme';
import { removalChips } from './brushes';
import { choices } from './choices';
import type { Drawing, ToolContext, Toolbar } from './context';
import type { setupEditPreview } from './edit-preview';

export type RoadPick = [x: number, y: number, reach: number];

export function setupRoadActions(
  context: ToolContext, drawing: Drawing, toolbar: Toolbar,
  edits: ReturnType<typeof setupEditPreview>,
  start: (mode: 'addlane' | 'reshape', point: RoadPick) => void,
  beginRamp: (entering: boolean, road: number, x: number, y: number) => void,
) {
  const { sim, report } = context;
  const panel = element('div', { hidden: true, id: 'road-properties' });
  const properties = element('p');
  const actions = element('div', { className: 'edit-actions' });
  const reason = element('p', { className: 'ui-feedback', hidden: true });
  panel.append(properties, actions, reason);
  find('#inspector-text').after(panel);
  let picked: RoadPick | undefined;

  function refresh(point?: RoadPick) {
    const [id, forward, reverse, speed, bus, backBus] = sim.inspected_road();
    if (point || id === undefined) {
      picked = point;
      reason.hidden = true;
    }
    panel.hidden = id === undefined || !picked;
    if (panel.hidden) return;
    exit.hidden = entrance.hidden = !sim.ramp_available(id);
    const type = toolbar.roads.find(r => r.forward === forward && r.backward === reverse && r.speed === speed);
    const kind = type?.name ?? (reverse ? 'Custom two-way' : 'Custom one-way');
    const lanes = (count: number, reserved: number) => count + (reserved ? ' (1 bus)' : '');
    setText(properties, `${kind} · ${speed} km/h · ${sim.road_width(id)} m wide\nForward ${lanes(forward, bus)} · Reverse ${lanes(reverse, backBus)}`);
  }

  function refuse(message: string) {
    reason.hidden = false;
    reason.textContent = message;
    report(message, 'refused');
  }

  function action(name: string, run: (id: number, point: RoadPick) => void, danger = false) {
    const control = button(name, '', () => {
      reason.hidden = true;
      const [id] = sim.inspected_road();
      if (id !== undefined && picked && sim.road_at(...picked) === id) run(id, picked);
      else refuse('Select the road again.');
    }, danger ? 'ui-danger' : '');
    actions.append(control);
    return control;
  }

  function rampAction(entering: boolean) {
    return action(entering ? 'Entrance' : 'Exit', (id, [x, y]) => {
      if (!sim.ramp_available(id)) return refuse('Select a level highway again.');
      beginRamp(entering, id, x, y);
    });
  }
  const exit = rampAction(false);
  const entrance = rampAction(true);
  action('Add lane', (id, point) => {
    const [x, y, radius] = point;
    if (!sim.kerb_matches(id, ...point)) return refuse('Select the outer lane of this road.');
    if (!sim.add_lane_preview(x, y, x, y, radius, false).length) return refuse(sim.preview_note());
    start('addlane', point);
  });
  action('Remove lane', (id, point) => {
    const twoWay = sim.inspected_road()[2] > 0;
    edits.confirm('Remove outside lane', () => {
      try {
        const data = sim.remove_kerb_lane(id, ...point, false);
        const line = data.subarray(1);
        const [dx, dy] = heightOffset();
        sim.preview_heights().forEach((height, i) => {
          line[2 * i] += dx * height;
          line[2 * i + 1] += dy * height;
        });
        drawing.highlightRoad(line, lane_width(), REFUSED);
        const hint = twoWay ? 'Remove the highlighted lane. Tap the other side to switch.' : 'Remove the highlighted lane';
        return [priced(sim, [hint], data[0]), false];
      } catch (reason) {
        return [[String(reason)], true];
      }
    }, () => {
      sim.remove_kerb_lane(id, ...point, true);
      report('Lane removed', 'upgrade');
      return true;
    }, (x, y) => {
      point = [x, y, context.reach()];
    });
  }, true);
  action('Reshape', (id, point) => {
    const pick = sim.reshape_pick(...point);
    if (pick.length !== 4 || pick[3] !== id || pick[2]) return refuse('Select a bendable road away from a junction.');
    start('reshape', point);
  });
  action('Upgrade', (_, [x, y, radius]) => {
    const select = document.createElement('select');
    select.ariaLabel = 'Upgrade to';
    select.add(new Option('Choose a road', ''));
    const types = choices('road-type');
    for (const [i, road] of toolbar.roads.entries()) {
      const lock = types[i].disabled;
      const option = new Option(road.name + (lock ? ` · Level ${sim.road_type_unlocks_at(i)}` : ''), String(i));
      option.disabled = lock;
      select.add(option);
    }
    const path = new Float32Array([x, y]);
    edits.confirm('Upgrade road', () => {
      if (!select.value) return [['Choose the same one-way road to reverse traffic.'], true];
      const road = toolbar.roads[Number(select.value)];
      sim.set_road_lanes(road.forward, road.backward);
      try {
        sim.upgrade_preview(path, radius, road.speed / 3.6);
        drawing.showLayout(sim.preview_note());
        return edits.current();
      } finally {
        toolbar.chooseLanes();
      }
    }, () => {
      const road = toolbar.roads[Number(select.value)];
      sim.set_road_lanes(road.forward, road.backward);
      const built = sim.upgrade_build(path, radius, road.speed / 3.6);
      toolbar.chooseLanes();
      if (built) report('Road changed', 'upgrade');
      return built;
    }, select);
  });
  function heightOffset() {
    const { projection } = context.view;
    return projection.ground(0, -context.scene.elevation * projection.rise);
  }

  action('Remove road', id => {
    edits.confirm('Remove road', () => {
      const [dx, dy] = heightOffset();
      drawing.highlightRoad(sim.route_at(dx, dy), sim.road_width(id), REFUSED);
      return [removalChips(sim, sim.removes_auxiliary_lane(id) ? 'Remove ramp and auxiliary lane' : 'Remove this entire segment and its vehicles',
        sim.demolish_gives(id), sim.demolish_access_loss(id)), false];
    }, () => {
      sim.demolish(id);
      report('Road removed');
      return true;
    });
  }, true);
  return refresh;
}
