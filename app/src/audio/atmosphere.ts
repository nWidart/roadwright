import type { TownMap } from '../map/scene';
import type { Bounds } from '../map/camera';
import { townAudio } from '../sound';
import { audioPreferences } from './preferences';
import { createEnvironment } from './environment';
import { createScore, pieces } from './score';
import { playlist } from './playlist';
import { playStreet, streetDetail } from './street';

const HISTORY = 'roadwright.music-history';

function readHistory() {
  try { return localStorage.getItem(HISTORY); }
  catch { return null; }
}

export function setupAtmosphere({ sim, scene, catalogue }: TownMap, floats: number, daySeconds: number) {
  const music = playlist(pieces, readHistory());
  const population = () => sim.glance()[0];
  let environment: ReturnType<typeof createEnvironment> | undefined;
  let score: ReturnType<typeof createScore> | undefined;
  let nextView = 0;
  const lastStreet = new Map<string, number>();

  return (frame: Float32Array, bounds: Bounds, zoom: number, paused: boolean) => {
    const out = townAudio();
    if (!out) return;
    const now = out.context.currentTime;
    const levels = audioPreferences();

    // Read the same vehicles the player sees before any further calls to
    // WASM can move their memory. A quarter second is plenty for a fade.
    if (levels.environment && now >= nextView) {
      environment ??= createEnvironment(out.context, out.environment, scene.terrain, (view, time) => {
        const detail = streetDetail(sim.buildings(), catalogue, view, new Set(sim.closed_buildings()));
        if (!detail || time < (lastStreet.get(detail.sound) ?? -Infinity) + 180) return false;
        playStreet(detail, out.environment, out.buffers);
        lastStreet.set(detail.sound, time);
        return true;
      });
      const hour = (6 + sim.time() * 24 / daySeconds) % 24;
      environment.update(frame, floats, bounds, zoom, paused, hour, scene.plotBounds);
      nextView = now + 0.25;
    } else if (!levels.environment && environment && out.environment.gain.value < 0.0001) {
      environment.stop();
      environment = undefined;
    }

    // Only the playlist needs dates, to recognise a piece across reloads.
    const frequency = levels.music ? levels.frequency : 'off';
    if (frequency === 'off' && out.music.gain.value >= 0.0001) return;
    if (score && frequency === 'off') {
      score.stop();
      score = undefined;
    }
    const index = music.next(now, frequency, population, Date.now() / 1000);
    if (index !== undefined) {
      score ??= createScore(out.context, out.music);
      score.start(index, population());
      try { localStorage.setItem(HISTORY, music.save()); }
      catch { /* The choices still last for this visit. */ }
    }
    score?.tick();
  };
}
