import { sandbox } from '../towns/keep';
import { Sim, growth_slows_at, growth_stops_at, pay_floor, pay_on_time, full_rate_workers, pay_extra, pay_delivery } from '../pkg/sim_wasm.js';
import { find, setText } from '../dom';
import { MissionCard } from './mission';
import { unlockNames } from './unlocks';
import { dollars } from './pay';
import { setLock } from '../tools/strip';
import { type SoundName } from '../sound';
import { choices, itemsOfGroup, type Picker, type Tool } from '../tools/choices';

export function setupProgress(
  sim: Sim, missionCard: MissionCard, pickers: Partial<Record<Tool, Picker>>,
  report: (message: string, sound: SoundName) => void,
) {
  const townWarning = find('#town-warning');

  // Milestones: the progress card under the town, and the choices that are
  // still locked.
  const milestone = find('#milestone');
  const milestoneBar = find<HTMLProgressElement>('#milestone-bar');
  const unlockList = find('#unlocks');
  const glancePeople = find('#glance-people');
  const glanceHappy = find('#glance-happy');
  const glanceDrives = find('#glance-drives');
  const drivesBar = find('#drives-bar');
  const drivesFill = find('#drives-fill');
  const drivesText = find('#drives');
  const growthSum = find('#growth-sum');
  /** The slowest drives the bar shows, as times as long as on empty roads. */
  const SLOWEST_SHOWN = 3;
  /** The city level last shown, or -1 before the first update. */
  let shownLevel = -1;
  let shownProgress = '';
  /** What the next milestone unlocks, by name. */
  let unlocks: string[] = [];

  /** Locks the choices that the town has not yet unlocked, each saying when
   *  it will, and the groups with nothing unlocked in them, and says which
   *  have just unlocked. */
  function showLocks(most: number) {
    const lock = (choice: HTMLInputElement, at: number) => setLock(choice.parentElement!, most < at ? { at, most } : null);
    for (const picker of Object.values(pickers)) {
      const ats = new Map(choices(picker.items).map((item) => [item, picker.unlocksAt?.(Number(item.value)) ?? 0]));
      for (const [item, at] of ats) lock(item, at);
      for (const tab of picker.tabs ? choices(picker.tabs) : []) {
        lock(tab, Math.min(...itemsOfGroup(picker, Number(tab.value)).map((item) => ats.get(item)!)));
      }
    }
    // Raised roads, all levels at once.
    const raisedAt = sim.elevation_unlocks_at();
    for (const level of choices('road-level')) {
      if (level.value !== '0') lock(level, raisedAt);
    }
    if (shownLevel < 0 || shownLevel >= most) return;
    const unlocked = unlockNames(sim, most, shownLevel);
    if (unlocked.length > 0) report(`Unlocked: ${unlocked.join(', ')}`, 'unlock');
  }

  /** Where on the drives bar drives that take `times` as long as on empty
   *  roads go, in per cent. */
  function drivesAt(times: number): string {
    return `${(100 * Math.min(Math.max((times - 1) / (SLOWEST_SHOWN - 1), 0), 1)).toFixed(1)}%`;
  }

  /** Drives this many times as long as on empty roads stop the town growing. */
  const GROWTH_STOPS = growth_stops_at();
  find('#drives-stop').style.left = drivesAt(GROWTH_STOPS);
  /** Drives longer than this many times as long as on empty roads slow the
   *  town's growth. */
  const GROWTH_SLOWS = growth_slows_at();
  find('#drives-slows').style.left = drivesAt(GROWTH_SLOWS);

  /** The people in town and how far it is to the next milestone, how slow
   *  the drives to work are, how fast the town grows, and whether it has
   *  stopped growing. */
  function showProgress() {
    const [people, level, next, commute, drive, happy, growing] = sim.glance();
    const deck = sim.deck_enabled();
    const impact = find('#impact');
    const change = sim.commute_change();
    impact.hidden = !change;
    setText(impact, change);
    setText(find('#transport-pay'), sim.free_build() ? '' :
      `${dollars(pay_floor())} daily + ${dollars(pay_on_time())} for each of the first ${full_rate_workers()} workers on time, then ${dollars(pay_extra())} each. ${dollars(pay_delivery())} on delivery · ${sim.delivery_count()} loads to current buildings.`);
    const sum = deck ? missionCard.targets : sim.growth_sum();
    if (level !== shownLevel) {
      showLocks(level);
      shownLevel = level;
      unlocks = deck ? unlockNames(sim, level + 1) : [];
      unlockList.replaceChildren(...unlocks.map((name) => Object.assign(document.createElement('li'), { textContent: name })));
    }
    townWarning.hidden = deck || growing === 1;
    const text = [people, deck, level, next, missionCard.goals, commute.toFixed(1), Math.round(drive), Math.round(happy * 100), sum].join('/');
    if (text === shownProgress) return;
    shownProgress = text;
    glancePeople.textContent = `${people} ${people === 1 ? 'person' : 'people'}`;
    glanceHappy.hidden = happy < 0;
    glanceHappy.textContent = `${Math.round(happy * 100)}% happy`;
    glanceDrives.textContent = commute < 0 ? 'no drives yet' : `drives ${commute.toFixed(1)}×`;
    // Warns from where growth starts to slow: the warning chip shows once it stops.
    glanceDrives.toggleAttribute('data-slow', commute > GROWTH_SLOWS);
    milestone.replaceChildren(
      deck ? `City Level ${level} · ${missionCard.goals}/${missionCard.goalCount} goals` : `${sandbox ? 'Sandbox' : 'All tools'} · ${people} people`,
      Object.assign(document.createElement('small'), {
        textContent:
          deck ? `Level ${level + 1} · ${unlocks.length ? 'New roads and tools' : 'More buildings'}`
            : next ? 'City missions off' : 'Everything is unlocked',
      }),
    );
    unlockList.hidden = !deck;
    milestoneBar.hidden = !deck;
    milestoneBar.value = missionCard.goals / missionCard.goalCount;
    drivesBar.hidden = deck;

    drivesFill.style.width = drivesAt(commute);
    drivesBar.toggleAttribute('data-slow', commute >= GROWTH_STOPS);
    drivesText.textContent =
      commute < 0
        ? 'Waiting for commutes or deliveries.'
        : `Commutes and deliveries take ${commute.toFixed(1)}× as long as on empty roads. ` +
          (drive < 0 ? '' : `Completed trips average ${Math.round(drive)} s. `) +
          (deck ? "" : `Growth slows past ${GROWTH_SLOWS.toFixed(1)}× and stops at ${GROWTH_STOPS.toFixed(1)}×`);
    growthSum.textContent = sum;
  }

  return showProgress;
}
