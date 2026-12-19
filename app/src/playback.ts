import { announce, find, lessMotion } from './dom';
import { isMuted, play, setMuted } from './sound';

export function setupPlayback() {
  const pauseButton = find<HTMLButtonElement>('#pause');
  // Someone who asked their system for less motion starts paused.
  let paused = lessMotion.matches;

  function setPaused(now: boolean) {
    // A tape that stops low and starts high.
    if (now !== paused) play('pause', { rate: now ? 0.85 : 1.15 });
    paused = now;
    pauseButton.ariaLabel = paused ? 'Play' : 'Pause';
    pauseButton.setAttribute('aria-pressed', String(paused));
    document.body.toggleAttribute('data-paused', paused);
  }

  setPaused(paused);
  pauseButton.addEventListener('click', () => setPaused(!paused));
  // Picking a speed while paused plays at that speed, the one chosen too:
  // a click on a radio comes with every way to pick it, a change does not.
  find('#time .choices').addEventListener('click', (event) => {
    if (!(event.target instanceof HTMLInputElement)) return;
    if (paused) setPaused(false);
    else play('choose');
  });

  const muteButton = find<HTMLButtonElement>('#mute');
  const settingsMute = find<HTMLInputElement>('#settings-mute');

  function setMute(now: boolean) {
    setMuted(now);
    settingsMute.checked = now;
    muteButton.setAttribute('aria-pressed', String(now));
    announce(now ? 'Sound off' : 'Sound on');
  }

  settingsMute.checked = isMuted();
  settingsMute.addEventListener('change', () => setMute(settingsMute.checked));
  muteButton.setAttribute('aria-pressed', String(isMuted()));
  muteButton.addEventListener('click', () => setMute(!isMuted()));

  return {
    get paused() { return paused; },
    togglePause: () => setPaused(!paused),
    toggleMute: () => setMute(!isMuted()),
  };
}
