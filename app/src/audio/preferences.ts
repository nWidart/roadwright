export type AudioPreferences = {
  master: number;
  music: number;
  environment: number;
  effects: number;
  frequency: 'off' | 'occasional' | 'regular' | 'continuous';
};

const STORE = 'roadwright.audio';
const listeners = new Set<(settings: AudioPreferences) => void>();
let current: AudioPreferences | undefined;

function volume(value: number | undefined, fallback: number) {
  return typeof value === 'number' && Number.isFinite(value)
    ? Math.max(0, Math.min(100, Math.round(value))) : fallback;
}

function preferences(values: Partial<AudioPreferences>): AudioPreferences {
  const { frequency } = values;
  return Object.freeze({
    master: volume(values.master, 80),
    music: volume(values.music, 25),
    environment: volume(values.environment, 35),
    effects: volume(values.effects, 70),
    frequency: frequency === 'off' || frequency === 'regular' || frequency === 'continuous'
      ? frequency : 'occasional',
  });
}

export function audioPreferences(): AudioPreferences {
  if (current) return current;
  try {
    current = preferences(JSON.parse(localStorage.getItem(STORE) ?? '{}'));
  } catch {
    current = preferences({});
  }
  return current;
}

export function onAudioChange(callback: (settings: AudioPreferences) => void): void {
  listeners.add(callback);
}

export function setAudioPreferences(change: Partial<AudioPreferences>) {
  current = preferences({ ...audioPreferences(), ...change });
  try {
    localStorage.setItem(STORE, JSON.stringify(current));
  } catch { /* The mix still works for this visit. */ }
  for (const listener of listeners) listener(current);
}
