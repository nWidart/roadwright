import { DevConsole } from '../dev-console';
import { dollars, type Pay } from '../progress/pay';
import type { Sim } from '../pkg/sim_wasm.js';
import { sandbox, forgetTown } from './keep';

const playtests = import.meta.glob<string>('./playtests/level-*.json', { query: '?raw', import: 'default' });

export function setupCommands(
  sim: Sim, pay: Pay, mapLink: HTMLAnchorElement, newMapLink: HTMLAnchorElement,
  playtest?: (level: string, read: () => Promise<string>) => void,
) {
  /** Starts a new town at the map address `href`, in place of the one
   *  kept. */
  function restart(href: string) {
    if (sandbox) throw new Error('Exit the sandbox before restarting.');
    void forgetTown().then(() => location.assign(href), () => alert('Could not restart. Your town is unchanged.'));
  }

  const devConsole = new DevConsole([
    {
      name: 'playtest',
      args: '<5|10|18|25|100>',
      about: 'Starts a fresh copy of a town at the chosen level',
      run: ([level, extra]) => {
        if (!playtest) throw new Error('Exit the sandbox before starting a playtest.');
        const read = playtests[`./playtests/level-${level}.json`];
        if (!read || extra) throw new Error('Choose a level with playtest 5, 10, 18, 25 or 100.');
        devConsole.toggle();
        playtest(level, read);
      },
    },
    {
      name: 'unlock',
      about: 'Unlocks every road and building',
      run: () => {
        sim.unlock_everything();
        return 'Everything is unlocked.';
      },
    },
    {
      name: 'free',
      args: '[on|off]',
      about: 'Turns free build on or off: roads cost nothing',
      run: ([on]) => {
        if (on !== undefined && on !== 'on' && on !== 'off') throw new Error('Say on or off.');
        if (sandbox) throw new Error('Roads are always free in the sandbox.');
        pay.setFree(on === undefined ? !sim.free_build() : on === 'on');
        return `Free build ${sim.free_build() ? 'on' : 'off'}.`;
      },
    },
    {
      name: 'budget',
      args: '<dollars>',
      about: 'Adds dollars to the budget, or takes them away below zero',
      run: ([amount]) => {
        const added = Number(amount);
        if (!Number.isInteger(added)) throw new Error('Say how many dollars, such as budget 1000.');
        sim.add_budget(added);
        return `The crew has ${dollars(sim.budget())}.`;
      },
    },
    {
      name: 'restart',
      args: '[new|hamlet|<seed>]',
      about: 'Starts a new town on this map, a new map, the hamlet or map <seed>. The town kept is lost',
      run: ([on]) => {
        if (on === undefined) restart(mapLink.href);
        else if (on === 'new') restart(newMapLink.href);
        else if (on === 'hamlet') restart('?map=hamlet');
        else if (/^\d+$/.test(on)) restart(`?seed=${Number(on) >>> 0}`);
        else throw new Error('Say new, hamlet or a seed number.');
      },
    },
  ]);
  return devConsole;
}
