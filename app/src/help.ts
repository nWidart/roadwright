import { element, find } from './dom';
import { binding, keys } from './settings';
import { actionFor, options } from './keys';
import './help.css';

// Read the labels when Help opens. A player may have changed a shortcut
// since the last visit, and the history buttons use different keys on a Mac.
function shortcut(selector: string) {
  const control = find(selector);
  return control.dataset.key ?? control.getAttribute('aria-keyshortcuts') ?? '';
}

type Topics = Record<string, [name: string, detail: string, key?: string][]>;

function topics(generated: boolean): Topics {
  const tool = (name: string) => shortcut(`button[data-tool="${name}"]`);
  const mode = (name: string) => shortcut(`#road-modes label:has(input[value="${name}"])`);
  const space = actionFor(keys, 'Space');
  const pan = !space || space === 'pause' ? 'right-drag or hold Space and drag' : 'right-drag';
  const cancel = binding('stepBack');
  const fine = binding('straight');
  const pick = options.map(binding);
  return {
    Tools: [
      ['Touch controls', 'Drag in Look to pan. Pinch or use two fingers to move the map with any tool. Swipe the tool strip for more tools and Undo. Hold a tool to read its name.'],
      ['Aim', 'Tap a spot or drag the map under the target. Road starts in Aim. Check where it snaps, tap Start, choose the next point and tap Build. Back ends the road. Turn Aim off to draw directly. Options shows the tool choices.'],
      ['Look', 'Click a road, car, building or letter to inspect it. Pick a resident to follow their trip.', tool('look')],
      ['Map tooltips', 'With Look, hover or hold a finger on a building, road or junction. Choose an overlay for its reading. Turn tooltips off in Settings.'],
      ['Road', 'Click to start, then click to add each piece. Drag to draw one piece. Trace a bend or hold before moving to aim the start. Press the tool key again to change road groups.', tool('road')],
      ['Build', 'Choose a building card. Click beside a road or drag along it to place a row.', tool('build')],
      ['Building preview', generated ? 'Red shows air pollution and purple shows estimated noise. Moving a building previews its full potential at the new spot. Open Air or Noise to see one effect at a time. Select a penalty band to highlight matching plots.' : 'Solid red circles show air pollution. Dashed purple circles show noise. The estimate shows building satisfaction at this spot. Deductions are in points. Jobs, deliveries and traffic can change the score.'],
      ['Move a building', 'Use Look to open the building, choose Move, then click its new site beside a road.'],
      ['Junction', 'Choose Lanes and select a junction to preview improvements. Choose lights, signs or priority to set traffic rules.', tool('junction')],
      ['Layouts', 'Add turn lanes, a roundabout or a motorway interchange. Drag from the centre to rotate an interchange. Click to preview, then type an angle or use the arrows to turn by 1°. Click elsewhere to keep the angle or on a straight highway to align. Check the fit and choose Build. Locked interchanges can be previewed.', tool('layout')],
      ['Buses', 'Place and name stops in Bus stops, or click streets as you draw a line. Click an existing stop to share it. Workers can change buses once at a shared stop. Each stop reaches 100 m. The preview shows who gains or loses access to work. Choose Performance in the line manager to compare seven days of trips, waits and missed connections. With Look, hover over a shelter for the next arrival. Click for times in each direction, occupied seats and who is waiting for each destination. Click a bus to see its passengers.', tool('bus')],
      ['Service schedule', 'Choose Schedule in Fleet or while drawing a line. Set the start hour and bus count for each period. Zero turns off pickups. Buses already carrying riders finish their trips. More buses shorten the gap until the minimum is reached. Match demand uses your busiest hours to suggest counts. The line reserves its peak fleet and pays only for scheduled hours.'],
      ['Towns & districts', 'Choose Towns beside Tiles on the bottom toolbar. Paint a town with a brush or drag a Box between two corners. Erase works with either shape. Right-drag to pan. Save a town to pin its name on the map and add districts inside it. Each building belongs where its centre falls.'],
      ['Markets', 'Choose a speciality for each town or district. Gold dots show staffed shops with the right deliveries. A faster route can bring in shoppers from farther away. Compare workers and visits under Across the border. Check nearby homes for noise and air pollution before placing a business.'],
      ...(generated ? [
        ['Production', 'Use Look on a producer. Assigned workers must arrive for their shift before a load can leave. More staff on site finish it faster. Work carries over between shifts. Check the commute, missing inputs, the exit and the route to a buyer.'],
        ['Shop capacity', 'Shops can serve more customers when staff arrive. If a shift ends, shoppers already inside finish their visit. Check free places in Look before adding a bus to a busy shop.'],
      ] as Topics[string] : []),
      ['City finances', 'Open the town overview, then City finances. Compare daily income and bills with cash changes that include rewards and purchases. Occupied homes and fully supplied shops pay tax. Wider and raised roads cost more to maintain. The forecast uses current schedules, taxes and roads with recent earnings.'],
      ['Fleet and fares', `Each bus costs $800 to buy and $60 per full day in service. Riders pay $3 once, including a transfer. The town earns $3 in funding for a completed ${generated ? 'commute' : 'ride'} and $6 more if it reaches the last stop within twice the empty-road drive plus one hour. Five to ten direct ${generated ? 'commutes' : 'trips'} cover a bus for a day.${generated ? ' Shoppers can ride to a shop and home, with one change each way. They pay fares and earn no funding.' : ''} Move an empty bus in Fleet, or pause a line to make all its buses available. If money runs out, resume service in the line manager when you can afford it. Open City finances in the town overview to check spending.`],
      ['Copy area', 'Drag a box or click two corners to copy whole road segments and plots. To filter the selection first, choose Layouts, then Select area.', shortcut('#copy-take')],
      ['Cut', 'Remove the selection and keep its layout. Residents leave when buildings come down. Undo restores the layout.', shortcut('#copy-cut')],
      ['Paste', 'Click to place a copy. Repeat to place more. Each paste uses the road budget and building cards.', shortcut('#copy-paste')],
      ['Bulldoze', 'Click a building or road to remove it. Choose a brush and drag to cut away part of a road.', tool('bulldoze')],
      ['Tiles', 'Click Tiles, then a green + to spend a token on a neighbouring map tile.', shortcut('#tiles-button')],
      ['Clear traffic', 'Choose Bulldoze, then Clear traffic. Drag over vehicles. Roads and buildings stay in place.', [binding('bulldoze'), pick[3]].join(' → ')],
      ['Tool choices', 'Pick an option in the current group. In Road, the first three keys set elevation. Road types start at the fourth key. You can also Tab to the toolbar, move with the arrow keys and press Space to choose.', pick.join('') === '1234567890' ? '1–9, 0' : pick.join(' ')],
    ],
    'Map and gestures': [
      ['Pan', `Drag with Look. With any tool, ${pan}. Hold the pan keys to move the map, even while using the keyboard cursor.`, [binding('up'), binding('left'), binding('down'), binding('right')].join(' ')],
      ['Fast pan', 'Hold with the pan keys to move the map twice as fast.', fine],
      ['Keyboard cursor', `Tab to the map. Hold ${fine} for fine steps. ${binding('confirm')} uses the current tool. Press ${cancel} to cancel.`, [binding('cursorUp'), binding('cursorLeft'), binding('cursorDown'), binding('cursorRight')].join(' ')],
      ['Rotate', 'On Mac, ⌘-click to turn 45° clockwise or ⌘-drag to rotate and tilt. You can also use the middle mouse button or Shift + right-drag. The curved arrows turn 45° at a time. Choose 3D to switch to a top-down view and back.', [shortcut('#turn-left'), shortcut('#turn-right')].join(' / ')],
      ['Zoom', 'Scroll the mouse wheel or use the zoom keys with the map focused.', binding('zoomIn') + ' / ' + binding('zoomOut')],
      ['Step back', 'Right-click or use this key to cancel a preview or stop drawing. Repeat to return to Look.', cancel],
      ['Undo', 'Take back the last edit, including a whole brush stroke.', shortcut('#undo')],
      ['Redo', 'Repeat an edit you undid.', shortcut('#redo')],
      ['Pause', 'Pause or resume the clock. Pick a speed to resume at that speed.', shortcut('#pause')],
      ['Mute', 'Turn game sounds off or on.', shortcut('#mute')],
      ['Watch traffic', `Hide the controls. Press ${cancel} to bring them back.`, binding('watch')],
      ['Help', 'Choose Show hints again to bring back tool hints and the first level guide.', shortcut('#reference-button')],
      ['Drive to work across two blocks', 'Place a home and workplace on different street sections. A resident must finish a drive through a junction to work. A long street alone does not count.'],
    ],
    'Drawing roads and modifiers': [
      ['Straight road', 'Hold while drawing to keep a road straight.', fine],
      ['Snap', 'Line up roads with nearby roads and junctions. Press again to switch snapping off.', shortcut('#snap')],
      ['Temporary snap', 'Hold to reverse the current snap setting. Release to restore it.', binding('unsnap')],
      ['Highways', 'Choose the speed and lanes. Choose Both sides to draw a divided highway. Click either road at the end of an interchange to extend both. Choose One side for a single one-way road.'],
      ['Exit and entrance', 'Choose a highlighted highway edge. Follow the arrows for an exit or start behind the merge for an entrance. Tap or drag to adjust the free end, then choose Build.'],
      ['Smooth taps', 'Tap ahead to follow the incoming street. Turn this off for straight taps. Mouse clicks already use the selected curve.'],
      ['Curve shape', 'Switch between a short turn with a straight end and one wide curve.', shortcut('#road-curves label')],
      ['Hold radius', 'Lock the curve radius while drawing. Press again to release it.', shortcut('#hold')],
      ['Adjust radius', 'Make the held radius smaller or larger.', `${shortcut('#hold-less')} / ${shortcut('#hold-more')}`],
      ['Bridges', `Choose Ground, Level 1 or Level 2 for the next road point. Use ${binding('raise')} to raise it or ${binding('lower')} to lower it one step.`, pick.slice(0, 3).join(' ')],
      ['Flip one-way', 'Reverse the traffic direction before building the first piece.', shortcut('#flip')],
      ['Slip lane', 'Draw a one-way ramp at a shallow angle from the right side of a road. Toggle the extra lane for slowing down or speeding up. With Snap on, point the Slip road tool at the centre of a four-way roundabout to preview all missing turns. Click to build them together.', shortcut('#slip-lane')],
    ],
    'Advanced roads': [
      ['Grid', 'Choose a block size. Click a corner, the end of the first side, then the opposite edge. Right-click to go back one step.', mode('grid')],
      ['Parallel', 'Choose a spacing. Point beside a road and click to build on that side.', mode('parallel')],
      ['Upgrade', 'Pick a road type and click or drag over roads. Drag to set one-way traffic direction or click a matching one-way road to reverse it.', mode('upgrade')],
      ['Add lane', 'Choose Normal or Bus. Click each end or drag along the road. Review the highlighted stretch and price, then choose Apply. Leave gaps for short bus lanes or start inside one to extend it. Undo removes the widening.', mode('addlane')],
      ['Bus lane', 'With Curve, choose Bus lane → to reserve the kerb in the drawing direction or Both ways. To convert a lane, choose Bus lane and click or drag on one side. Start on BUS to reopen it. Leave a lane for other traffic. No bus lanes on highways or roundabouts.', mode('buslane')],
      ['Bus turns and stops', 'A blue sign marks the start. Buses favour these lanes and merge back at the end. Place a stop on the lane for a kerbside shelter. Cars and freight turn from the next lane and may cross for driveways. Manual lane connections still apply.'],
      ['Reshape', 'Click a ground road to bend it or a junction to move it. Click again to confirm, or drag and release to build at the preview price. Occupied driveways must still reach the road.', mode('reshape')],
    ],
    Junctions: [
      ['Lane connections', 'Pick an incoming lane, then click an outgoing lane to add or remove a turn.'],
      ['Traffic lights', 'Click a junction to add lights or edit the phases and green times.'],
      ['Stop and yield signs', 'Click the road near the junction to add or remove a sign on that approach.'],
      ['Priority road', 'Click a road to give it priority from end to end. Crossing roads give way.'],
    ],
    'Traffic overlays': [
      ['Cycle overlays', 'Switch layers with one click or cycle with the shortcut. Close Overlays to keep the key, or choose Off to clear the map.', shortcut('#overlay-button')],
      ['Filter the map', 'Select a colour in the key to show just those matches. Find next takes you to each in turn. Select the colour again to show everything.'],
      ['Statistics', 'Open Statistics from Overlays or the town summary. Move the slider to compare the same half hour across all six charts. Map buttons return to current conditions.'],
      ['Lane delay', 'See seconds lost per lane. Inspect a road with Look for queues and recent delays.'],
      ['Road speed', 'Compare travel time on the slowest lane with driving at the limit. A value of 2 means twice as long.'],
      ['Logistics', 'Check freight routes for delays. Use Look on a shop to see which goods it needs. Medium and large shops order each product separately.'],
      ['Bus demand', 'Estimated reach shows which workers can get to work by bus, directly or with one change. Larger circles (homes) and squares (jobs) mean more workers. Choose No link and Find next to trace one commute at a time, busiest first. Commuting now counts workers walking, driving or aboard a bus. Zoom in for individual buildings.'],
      ['Road use', 'Count vehicles on each lane right now. A quiet lane may still carry many trips.'],
      ['Trip access', 'Check for routes to the places a building needs. A route can exist before anyone arrives.'],
      ['Noise', generated ? 'Street shading estimates recent traffic noise. Inspect a home for measured passes and nearby businesses. Route trucks around homes while keeping buyers supplied.' : 'See how much noise reduces satisfaction at each home.'],
      ['Air pollution', generated ? 'Nearby sources add together. Industrial sites emit less when idle. Inspect a home to find its largest source and leave more space when building.' : 'See how much polluted air reduces satisfaction at each home.'],
      ['Happiness', 'Compare resident happiness across homes. Look shows building satisfaction based on needs. Scores are provisional while trip data is missing.'],
    ],
  };
}

export function setupReference(generated: boolean) {
  const open = find('#reference-button');
  const dialog = find<HTMLDialogElement>('#reference');
  const search = find<HTMLInputElement>('#reference-search');
  const results = find('#reference-results');
  const status = find('#reference-nav [role=status]');
  const browse = find('#reference-browse');
  const empty = find('#reference-empty');
  let groups: Topics;
  let rows: HTMLElement[] = [];

  function filter() {
    const query = search.value.trim().toLowerCase();
    const words = query.split(/\s+/);
    // A single key like R would otherwise match nearly every description.
    const byKey = query && Object.values(groups).flat().some(([, , key]) => key?.toLowerCase() === query);
    rows = [];
    results.replaceChildren();
    for (const [topic, entries] of Object.entries(groups)) {
      const list = element('ul');
      for (const [name, detail, key] of entries) {
        const text = [topic, name, detail, key].join(' ').toLowerCase();
        const matches = byKey ? key?.toLowerCase() === query : words.every(word => text.includes(word));
        if (!matches) continue;
        const row = element('li', { tabIndex: rows.length ? -1 : 0 });
        row.append(element('strong', { textContent: name }), element('span', { textContent: detail }));
        if (key) row.append(element('kbd', { textContent: key }));
        rows.push(row);
        list.append(row);
      }
      if (list.childElementCount) results.append(element('h3', { textContent: topic }), list);
    }
    results.scrollTop = 0;
    browse.hidden = rows.length === 0;
    empty.hidden = rows.length > 0;
    status.textContent = rows.length ? `${rows.length} ${rows.length === 1 ? 'result' : 'results'}` : 'No results';
  }

  open.addEventListener('click', event => {
    groups = topics(generated);
    search.value = '';
    filter();
    // A shortcut should return to the map or control the player was using.
    if (event.isTrusted) open.focus();
    dialog.showModal();
  });
  find('#reference-close').addEventListener('click', () => dialog.close());
  search.addEventListener('input', filter);
  // Keep the entire list one Tab stop, wherever the reader got to.
  results.addEventListener('focusin', (event) => {
    const previous = results.querySelector<HTMLElement>('[tabindex="0"]');
    if (previous) previous.tabIndex = -1;
    (event.target as HTMLElement).tabIndex = 0;
  });
  dialog.addEventListener('keydown', (event) => {
    // Typing in Help must never switch tools, undo an edit or move the map.
    event.stopPropagation();
    if (event.isComposing) return;
    if (event.key === 'Escape') {
      event.preventDefault();
      dialog.close();
      return;
    }
    const at = rows.indexOf(event.target as HTMLElement);
    if (at < 0 && event.target !== search) return;
    let next;
    if (event.key === 'ArrowDown') next = rows[at + 1];
    else if (at < 0) return; // Leave Home and End to the search field.
    else if (event.key === 'ArrowUp') next = rows[at - 1] ?? search;
    else if (event.key === 'Home') next = rows[0];
    else if (event.key === 'End') next = rows.at(-1);
    else return;
    event.preventDefault();
    next?.focus();
  });
  return dialog;
}
