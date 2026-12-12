import type { AudioPreferences } from './preferences';

type Frequency = AudioPreferences['frequency'];
type Piece = { name: string; seconds: number };
type Play = { name: string; at: number; inRound: boolean };

function history(saved: string | null, pieces: readonly Piece[]): Play[] {
  try {
    const plays = JSON.parse(saved ?? '[]');
    if (Array.isArray(plays) && plays.length <= pieces.length &&
        new Set(plays.map(p => p.name)).size === plays.length &&
        plays.every(p => pieces.some(piece => piece.name === p.name) &&
          Number.isFinite(p.at) && typeof p.inRound === 'boolean')) return plays;
  } catch { /* Start a fresh round if storage is damaged. */ }
  return [];
}

/** Times are in seconds. Use the audio clock so speeding up the town never
 *  brings the next piece forward. Only the recent choices survive a reload. */
export function playlist(pieces: readonly Piece[], saved: string | null, random = Math.random) {
  let recent = history(saved, pieces);
  let mode: Frequency | undefined;
  let end = 0;
  let due = 0;

  function rest(frequency: Frequency) {
    if (frequency === 'occasional') return 180 + random() * 180;
    if (frequency === 'regular') return 60 + random() * 90;
    return 0;
  }

  function next(now: number, frequency: Frequency, people: () => number, date = now) {
    if (frequency !== mode) {
      // Let the player hear their choice when switching the music on.
      if (mode === undefined) {
        recent = recent.filter(play => play.at <= date);
        due = now + (frequency === 'occasional' ? 30 + random() * 45 : 0);
      } else {
        due = end > now ? end + rest(frequency) : now;
      }
      mode = frequency;
      if (mode === 'off') end = 0;
    }
    if (mode === 'off' || now < due) return;

    // Draw without replacement. Even on Continuous, keep the last two
    // pieces out of the opening of the next round.
    if (recent.length === pieces.length && recent.every(p => p.inRound)) {
      for (const p of recent) p.inRound = false;
    }
    const choices = pieces.map((piece, index) => {
      const last = recent.find(p => p.name === piece.name);
      const ready = last && mode === 'occasional' ? last.at + 1800 : 0;
      return { index, last, ready };
    }).filter(({ last }) => !last || !last.inRound);
    let available = choices.filter(c => date >= c.ready);
    if (!available.length) {
      due = now + (Math.min(...choices.map(c => c.ready)) - date);
      return;
    }
    const older = available.filter(c => !c.last || !recent.slice(-2).includes(c.last));
    if (older.length) available = older;

    // Favour quieter pieces early on, but let any town hear the whole set.
    const size = Math.min(1, Math.sqrt(people() / 2500));
    const weights = available.map(c => 1 + 2 * (1 - Math.abs(size - c.index / (pieces.length - 1))));
    let roll = random() * weights.reduce((sum, weight) => sum + weight, 0);
    const chosen = available.find((_, i) => (roll -= weights[i]) < 0) ?? available[0];
    const piece = pieces[chosen.index];
    recent = recent.filter(p => p.name !== piece.name);
    recent.push({ name: piece.name, at: date, inRound: true });
    end = now + piece.seconds;
    due = end + rest(mode);
    return chosen.index;
  }

  return { next, save: () => JSON.stringify(recent) };
}
