import { announce, find } from '../dom';
import { isNew, resetHints, used } from '../hints';
import { helpPinned, restoreGuide } from '../desktop';
import { binding } from '../settings';
import type { JunctionTool } from '../junctions/junction';
import { isInterchange, LayoutTool } from './layouts';
import { BULLDOZE_MODES } from './toolbar';
import { checked, chosen, roadMode, type Tool, type RoadMode } from './choices';
import type { ToolContext } from './context';

const HELP: Record<Tool, string> = {
  look: 'Click a road, car, building or letter to inspect it. Drag to move the map. Scroll to zoom.',
  get road() { return `Drag to draw or bend a road. Hold to aim the start. Right-drag moves the map. ${binding('road')} again: next group.`; },
  get build() { return `Click beside a road to put up a building, or drag along the road for a row. ${binding('build')} again: next kind.`; },
  // Says what the way chosen does: see `BULLDOZE_MODES`.
  bulldoze: '',
  // Says what the control chosen does: see `JunctionTool.help`.
  junction: '',
  layout: LayoutTool.HELP,
  get bus() { return `Click a route to select it. ${binding('stepBack')} or right-click undoes a stop edit.`; },
  get copy() { return `Right-drag to pan. ${binding('stepBack')} or right-click to finish.`; },
};

const HELP_MODES: Record<Exclude<RoadMode, 'road'>, string> = {
  get grid() { return `Click corner 1, click to set baseline length & angle, then click to expand grid blocks. Right-click or ${binding('stepBack')} steps back.`; },
  parallel: 'Point beside a road and click to build another alongside it, on that side.',
  upgrade:
    'Click a road, or drag along roads, to make them the kind chosen. One-way: they run the way you drag; click one to turn it round.',
  buslane: 'Start on the side you want. Drag along connected roads, then release to paint. Start on a bus lane to restore regular traffic.',
  get reshape() { return `Click a road to bend it, or a junction to move it. Click again to confirm, or drag and release. ${binding('stepBack')} cancels.`; },
  get addlane() {
    if (chosen('extra-lane')) return 'Choose the start and end beside a town road. Leave a gap or start on a bus lane to extend it.';
    return `Click each end or drag along the side where the lane goes. Point into a lane the road has already to make it longer. ${binding('stepBack')} or right-click: start again.`; },
};

function drawingHint(continuing: boolean) {
  const action = continuing ? 'Click to carry on from + or choose New street.' : 'Click to build this piece and carry on.';
  return `${action} ${binding('straight')} for straight roads. ` +
    `Hold ${binding('unsnap')} to switch snapping. ${binding('stepBack')} or right-click to stop.`;
}

export function setupToolHints(context: ToolContext, junctions: JunctionTool) {
  const { sim, scene: { bounds }, showPreview } = context;
  const help = find('#help');
  /** The hint of what was last in hand: see `showPreview`. */
  let hintInHand = '';

  /** How to use what is in hand, and the key that counts how often it came
   *  to hand. */
  function helpInHand(tool: Tool, mode: RoadMode): [string, string] {
    if (tool === 'layout' && isInterchange(chosen('layout'))) {
      const controls = matchMedia('(pointer: coarse)').matches ? 'Tap to set the angle · Two fingers to pan'
        : `${binding('smaller')} ${binding('larger')} to turn 1° · Right-drag to pan`;
      return ['interchange', `Dry land or straight highway · Drag to rotate · ${controls}`];
    }
    if (tool === 'junction') {
      const control = checked('junction').value;
      return [`junction-${control}`, junctions.help(control)];
    }
    if (tool === 'bulldoze') {
      const way = chosen('bulldoze-mode');
      return [`bulldoze-${way}`, BULLDOZE_MODES[way].help];
    }
    if (tool === 'road' && mode !== 'road') return [`road-${mode}`, HELP_MODES[mode]];
    if (tool === 'road' && checked('road-type').parentElement?.dataset.name === 'Slip road') {
      return ['slip-road', 'Draw from a kerb. With Snap on, click the centre of a four-way roundabout for matching turns.'];
    }
    return [tool, HELP[tool]];
  }

  function show(tool: Tool, moving: boolean, extra: string[], nextStep: string, continuing: boolean) {
    const mode = roadMode();
    // Browsing road tools is free. Count an edit when it succeeds.
    const [key, text] = helpInHand(tool, mode);
    if (key !== hintInHand) {
      hintInHand = key;
      if (tool === 'look' || tool === 'build' || tool === 'bus') used(key);
    }
    const drawing = tool === 'road' && mode === 'road' && sim.road_drawing();
    // What the next click does, while a road is drawn.
    const empty = tool === 'look' && bounds().left === Infinity && sim.deck_enabled();
    if (nextStep && !context.input.target) {
      help.textContent = nextStep;
      return;
    }
    if (context.input.press?.startedRoad) {
      help.textContent = 'Release to build · Drag back to cancel';
      return;
    }
    if (context.input.target) {
      const next = continuing ? 'Continue from + or choose New street' : 'Move to the next point · Back ends the road';
      help.textContent = drawing ? next : 'Drag the map or tap a spot to aim';
      return;
    }
    const hint = drawing ? drawingHint(continuing) : empty ? `${binding('road')} to draw a street · Drag to pan · Scroll to zoom` : isNew(key) || helpPinned() ? text : '';
    help.textContent = moving ? `Click beside a road to move the building · ${binding('stepBack')} cancels`
      : hint ? [hint, ...extra].join(' ') : '';
  }

  /** Shows the help line of every tool again, as for a new player. */
  function bringBackHints() {
    resetHints();
    restoreGuide();
    // Count the hint in hand again, as a first use.
    hintInHand = '';
    showPreview();
    announce(help.textContent || 'Hints are back');
  }

  find('#hints').addEventListener('click', () => {
    find<HTMLDialogElement>('#reference').close();
    bringBackHints();
  });
  return { show, edited() { used(hintInHand); } };
}
