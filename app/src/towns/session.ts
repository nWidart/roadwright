import { Sim } from '../pkg/sim_wasm.js';
import { find } from '../dom';
import {
  activeName,
  addTown,
  slots,
  available,
  prepare,
  sandbox,
  keepNow,
  keepTown,
  keptPeople,
  openTown,
  townKept,
  tryAgain,
  type Camera,
  type MapName,
} from './keep';
import { townLibrary, uniqueName } from './library';
import { setupSandbox } from './sandbox';
import { scenario } from './scenarios';
import { generatedPlay } from './file';

/** A map nobody has seen: the one made up from this is new. */
const newSeed = () => crypto.getRandomValues(new Uint32Array(1))[0];

export async function startTown() {
  await prepare();
  /** The map that the address links to, if it does: `?map=hamlet` for the
   *  first hamlet, `?seed=N` for the one made up from N. A link starts a new
   *  town on its map. */
  const params = new URLSearchParams(location.search);
  // Scenarios use the hamlet country. The game bytes carry the challenge
  // and its progress, so a kept game needs no special browser storage.
  const linkedScenario = scenario(params.get('scenario') ?? '');
  const linked: MapName | null =
    linkedScenario || params.get('map') === 'hamlet' ? 'hamlet' : params.has('seed') ? Number(params.get('seed')) >>> 0 : null;
  // Only the play address and the sandbox reopen a save. The sandbox
  // keeps its own copy in this tab, even on a map from a link.
  const useSave = sandbox || linked === null;
  const kept = useSave ? await openTown((game) => Sim.load(game)) : 'none';
  const opened = typeof kept === 'object' ? kept : null;
  /** Only this mode's own town is kept automatically. A regular map from
   *  a link becomes that town on the first edit if none is kept. Replacing
   *  any existing town, even one that failed to open, needs confirmation. */
  let mine = opened !== null || (useSave && !townKept());
  const mapName: MapName = opened?.town.map ?? linked ?? newSeed();
  const sim = opened?.game ?? (linkedScenario && Sim.scenario(linkedScenario.id)) ??
    (mapName === 'hamlet' ? new Sim() : sandbox ? Sim.made_up(mapName) : Sim.generated(mapName));
  if (opened?.town.designs) sim.restore_designs(Int32Array.from(opened.town.designs));
  if (opened?.town.boarding?.length) sim.restore_boarding(Uint32Array.from(opened.town.boarding));
  const scenarioId = sim.scenario_name();
  const currentScenario = scenario(scenarioId);
  sim.set_generated_play(generatedPlay(mapName, sandbox));

  function town(camera: Camera | null) {
    return {
      map: mapName,
      scenario: scenarioId,
      camera,
      people: sim.glance()[0],
      designs: Array.from(sim.building_designs()),
      boarding: Array.from(sim.boarding_ids()),
      game: sim.save(),
    };
  }

  if (sandbox) {
    sim.unlock_everything();
    sim.set_free_build(true);
  }

  const mapLink = find<HTMLAnchorElement>('#map-link');
  mapLink.textContent = currentScenario?.name ?? (mapName === 'hamlet' ? 'The first hamlet' : `Map ${mapName}`);
  mapLink.href = currentScenario?.href ?? (mapName === 'hamlet' ? '?map=hamlet' : `?seed=${mapName}`);
  const newMapLink = find<HTMLAnchorElement>('#new-map');
  newMapLink.href = `?seed=${newSeed()}`;
  if (params.has('new') && !sandbox && linked !== null && available()) {
    // A menu choice always gets a separate slot. Shared links still ask
    // before replacing a save.
    try {
      const names = new Set((await slots()).map(slot => slot.name.toLowerCase()));
      const name = uniqueName(mapLink.textContent, names);
      await addTown(town(null), name, true);
      mine = true;
      history.replaceState(null, '', '?play');
    } catch { /* The warning below leaves the map available for export. */ }
  }
  const keepNote = find('#keep-note');
  const keepRetry = find<HTMLButtonElement>('#keep-retry');
  const keepThis = find<HTMLButtonElement>('#keep-this');
  const keepClose = find<HTMLButtonElement>('#keep-note-close');
  const keepInstead = find<HTMLDialogElement>('#keep-instead');

  function setupSaving(camera: () => Camera | null, announce: (message: string) => void, preview: () => string) {
    /** The player changed this game: built something. */
    function townChanged() {
      // Once the line that this game is not kept shows, there is no more to do.
      if (mine || !keepThis.hidden) return;
      // The player's first change in a game that is not the kept town. With no
      // town kept, it is the town to keep from now on, whatever is taken back
      // after. A town that is kept stays: the game says that this one is not.
      if (townKept()) showNotKept();
      else makeMine();
    }

    /** The play address reopens the regular town. Keep the sandbox address
     *  when replacing a sandbox that did not open. */
    function makeMine() {
      mine = true;
      if (!sandbox && location.search) history.replaceState(null, '', '?play');
      for (const part of [keepNote, keepThis, keepRetry]) part.hidden = true;
      keepClose.hidden = false;
    }

    /** Says something about keeping the town, until the player puts it away. */
    function showKeepNote(message: string) {
      find('#keep-note-text').textContent = message;
      keepNote.hidden = false;
      announce(message);
    }
    keepClose.addEventListener('click', () => (keepNote.hidden = true));
    keepRetry.addEventListener('click', tryAgain);
    /** What the line says where the town that is kept did not open. */
    const refused =
      kept === 'failed'
        ? 'The saved town could not be opened. This is a new map.'
        : kept === 'crashed'
          ? 'Your town did not open last time. This is a new map.'
          : null;
    if (refused) showKeepNote(refused);
    else if (params.has('new') && !mine) showKeepNote('Could not save this game. Use Menu to save or export it before leaving.');
    else if (!sandbox && !available()) showKeepNote('Browser storage is unavailable. Export your town before leaving.');
    // A town taken for crashed can be opened all the same, for as long as it
    // is kept.
    keepRetry.hidden = kept !== 'crashed';

    /** The town that the browser keeps, in a few words. */
    function keptTown(): string {
      if (activeName) return `“${activeName}”`;
      const people = keptPeople();
      if (people === null) return 'The saved town';
      return `Your town of ${people} ${people === 1 ? 'person' : 'people'}`;
    }

    /** Says that this game is not being kept, and which town is, with the
     *  button that keeps this one instead. The line stays for as long as that
     *  is so: it has no cross. Where the town kept did not open, the line that
     *  said so says this too. */
    function showNotKept() {
      keepThis.hidden = false;
      keepClose.hidden = true;
      showKeepNote(refused ? `${refused} It is not kept.` : `This town is not kept. ${keptTown()} is.`);
    }

    /** The town as it is now, to keep. */
    function snapshot() {
      const save = town(camera());
      if (sandbox) return save;
      try { return { ...save, preview: preview() }; }
      catch { return save; }
    }

    const library = townLibrary(snapshot, () => mine, makeMine, (original, free) => {
      // Only the new simulation loses its missions. The library saves both
      // snapshots and changes the active town in one transaction.
      const copy = Sim.load(original.game);
      try {
        copy.unlock_everything();
        copy.set_free_build(free);
        return { ...original, game: copy.save() };
      } finally {
        copy.free();
      }
    });
    setupSandbox(mapLink.href, () => mine, snapshot, currentScenario?.name);

    // The town is kept by itself only while it is the town the browser keeps.
    let fits = true;
    keepTown(
      () => (mine ? snapshot() : null),
      (fitted) => {
        if (!fitted && fits) {
          showKeepNote(sandbox ? 'Could not save this sandbox. Reloading may lose changes.' :
            'Could not autosave. Check browser space and other tabs. Export your town before leaving.');
        }
        fits = fitted;
      },
    );

    // "Keep this one instead" asks first, and names the town that is kept.
    // Nothing is written until the answer is yes, so no leaves all as it was.
    let pressedOutside = false;
    keepThis.addEventListener('click', () => {
      find('#keep-instead-lost').textContent = `${keptTown()} will be replaced.`;
      keepInstead.returnValue = '';
      pressedOutside = false;
      keepInstead.showModal();
    });
    keepInstead.addEventListener('close', async () => {
      const yes = keepInstead.returnValue === 'yes';
      if (yes && await keepNow(snapshot)) {
        // This is the kept town from now on, as any other.
        makeMine();
        announce('This town is kept now.');
        return;
      }
      // No, or the town could not be kept, for want of room or after a crash:
      // all is as it was, with the focus on the button.
      if (yes) showKeepNote(`This town could not be kept. ${keptTown()} is still kept.`);
      keepThis.focus();
    });
    // A click outside the question means no: a press that starts and ends
    // on what is behind it. The question is all form inside its edge, so a
    // click behind it is on the dialog itself and outside its box.
    const outside = ({ clientX: x, clientY: y }: MouseEvent) => {
      const box = keepInstead.getBoundingClientRect();
      return x < box.left || x > box.right || y < box.top || y > box.bottom;
    };
    keepInstead.addEventListener('pointerdown', (event) => (pressedOutside = outside(event)));
    keepInstead.addEventListener('click', (event) => {
      if (event.target === keepInstead && pressedOutside && outside(event)) keepInstead.close();
      pressedOutside = false;
    });

    return { library, townChanged };
  }

  return { sim, opened, currentScenario, mapLink, newMapLink, keepInstead, setupSaving };
}
