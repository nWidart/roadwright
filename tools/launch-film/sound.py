"""Mixes the music, the street and the game's own sounds for the launch film.

    python sound.py --out mix.wav [--stems FOLDER]

Every sound that follows a click is placed from the take's log, so it stays
with the picture when a take is recorded again.
"""
import argparse
import subprocess
from functools import lru_cache
from pathlib import Path

import numpy as np
from scipy.io import wavfile
from scipy.ndimage import maximum_filter1d, uniform_filter1d
from scipy.signal import butter, istft, resample_poly, sosfiltfilt, stft

from film import BEAT, END, HERE, SECONDS, SPLIT, START, WORK, bar, log

RATE = 48000
GAME = HERE.parents[1] / "app/public/sounds"
FOUND = WORK / "audio"
N = int(SECONDS * RATE)


@lru_cache(None)
def read(path, start=0.0, seconds=None):
    cmd = ["ffmpeg", "-v", "error", "-ss", str(start)] + (["-t", str(seconds)] if seconds else []) + ["-i", str(path), "-f", "f32le", "-ac", "2", "-ar", str(RATE), "-"]
    data = np.frombuffer(subprocess.run(cmd, check=True, capture_output=True).stdout, np.float32).reshape(-1, 2).astype(np.float64)
    data.setflags(write=False)
    return data


def db(x):
    return 10 ** (x / 20)


def band(x, low=None, high=None):
    if low:
        x = sosfiltfilt(butter(2, low, "hp", fs=RATE, output="sos"), x, axis=0)
    if high:
        x = sosfiltfilt(butter(2, high, "lp", fs=RATE, output="sos"), x, axis=0)
    return x


def rate(x, speed):
    """Play faster and higher, or slower and lower."""
    at = np.arange(0, len(x) - 1, speed)
    return np.stack([np.interp(at, np.arange(len(x)), x[:, c]) for c in range(2)], axis=1)


def fade(x, rise=0.003, fall=0.02):
    x = x.copy()
    a, b = (max(1, min(len(x) // 2, int(s * RATE))) for s in (rise, fall))
    x[:a] *= np.linspace(0, 1, a)[:, None] ** 2
    x[-b:] *= np.linspace(1, 0, b)[:, None] ** 2
    return x


def curve(points):
    """A level in dB over the whole film, from (time, dB) points."""
    t, v = zip(*points)
    return db(np.interp(np.arange(N) / RATE, t, v))[:, None]


class Track:
    def __init__(self):
        self.sound = np.zeros((N, 2))

    def add(self, x, t, gain=1.0, pan=0.0):
        i = round(t * RATE)
        x = x[max(0, -i):]
        i = max(0, i)
        x = x[:N - i]
        side = np.array([np.cos((pan + 1) * np.pi / 4), np.sin((pan + 1) * np.pi / 4)]) * np.sqrt(2)
        self.sound[i:i + len(x)] += x * gain * side


# --- Music ------------------------------------------------------------------

def music():
    """“Boulevard”: its first 14 bars from the third on, then its last ones."""
    song, first, bars = FOUND / "boulevard.mp3", 0.508, 4 * BEAT
    x, lap = np.zeros((N, 2)), int(0.02 * RATE)
    cut = round(bar(14) * RATE) - lap  # Just before the beat, so its attack is whole.
    a = read(song)[round((first + 2 * bars) * RATE):][:cut + lap].copy()
    b = read(song)[round((first + 56 * bars) * RATE) - lap:][:N - cut].copy()
    turn = np.linspace(0, np.pi / 2, lap)[:, None]
    a[-lap:] *= np.cos(turn)
    b[:lap] *= np.sin(turn)
    x[:cut + lap] += a
    x[cut:cut + len(b)] += b
    x[:240] *= np.linspace(0, 1, 240)[:, None]
    return x * curve([(0, -3), (bar(2) - 0.3, -3), (bar(2), 0), (bar(3), -0.5), (bar(6) - 0.4, -1), (bar(6), 0.8), (bar(8), 0), (bar(14), 0), (59.2, 0), (59.95, -60)])


# --- Street -----------------------------------------------------------------

@lru_cache(None)
def horn():
    """One clean car horn, with the crowd behind it taken out."""
    part = read(FOUND / "sfx/luilak.mp3", 176.4, 2.9)
    x = band(part, 300, 7000).mean(axis=1)
    f, t, s = stft(x, RATE, nperseg=2048, noverlap=1536)
    noise = np.abs(s[:, (t > 0.1) & (t < 0.7)]).mean(axis=1, keepdims=True)
    keep = np.clip(1 - 2.2 * noise / (np.abs(s) + 1e-9), 0.03, 1)
    _, y = istft(s * uniform_filter1d(keep, 3, axis=1), RATE, nperseg=2048, noverlap=1536)
    y = y[int(0.8 * RATE):int(2.55 * RATE)]
    y /= np.sqrt(uniform_filter1d(y ** 2, int(0.05 * RATE)) + 1e-3 * (y ** 2).max()) ** 0.75  # One steady press.
    y /= np.abs(y).max()
    return np.stack([y, y], axis=1)


def room(x, seconds=1.1, wet=0.35, seed=5):
    """Houses on both sides of the street."""
    rng = np.random.default_rng(seed)
    n = int(seconds * RATE)
    tail = rng.standard_normal((n, 2)) * np.exp(-np.arange(n) / RATE * 6.2 / seconds)[:, None]
    tail = band(tail, 300, 3800)
    tail[:int(0.022 * RATE)] = 0
    tail /= np.sqrt((tail ** 2).sum(axis=0))
    size = len(x) + n
    out = np.fft.irfft(np.fft.rfft(x, size, axis=0) * np.fft.rfft(tail, size, axis=0), size, axis=0)
    out[:len(x)] += x / wet * (1 - wet)
    return out * wet


def honk(seconds, semitones):
    x = horn()[:int(seconds * RATE * 2 ** (semitones / 12))]
    return room(fade(rate(x, 2 ** (semitones / 12)), 0.012, 0.05))


def street():
    track = Track()
    noise = band(read(FOUND / "sfx/street.ogg"), 60, 9000)

    def wide(start, seconds):
        # The recording has one channel. Two places in it make a street.
        a, b = (noise[int(s * RATE):int((s + seconds) * RATE), 0] for s in (start, start + 23))
        return np.stack([a * 0.85 + b * 0.35, b * 0.85 + a * 0.35], axis=1)

    def birds(start, seconds, rise, fall):
        x = band(wide(start, seconds), 1500)
        return fade(x / np.sqrt((x ** 2).mean()), rise, fall)

    # The jam: close, then from above, then quieter under the edit.
    bed = wide(204, bar(6) + 0.3)
    level = np.interp(np.arange(len(bed)) / RATE, [0, 0.05, bar(1), bar(2), bar(3), bar(5), bar(6) - 0.12, bar(6) + 0.05],
                      [0, 1, 1, 0.62, 0.5, 0.42, 0.3, 0])
    track.add(bed * level[:, None], 0, db(1))
    up, down = 3.8, -3.2  # B with D, and E with G: both sit in the music.
    for t, seconds, tone, gain, pan in (
            (BEAT, 0.16, up, -11, -0.15), (1.5 * BEAT, 0.34, up, -11, -0.15), (3 * BEAT, 0.6, down, -14, 0.45),
            (bar(1, 1), 0.2, up, -18, -0.5), (bar(1, 1.5), 0.2, up, -18, -0.5), (bar(1, 3), 0.75, down, -17, 0.1),
            (bar(2, 2.5), 0.3, up, -22, -0.4), (bar(3, 3), 0.5, down, -23, 0.3), (bar(4, 3.5), 0.25, up, -25, -0.3),
            (SPLIT + BEAT * 0.5, 0.16, up, -17, -0.9), (SPLIT + BEAT * 0.75, 0.3, up, -17, -0.9), (SPLIT + 2 * BEAT, 0.5, down, -19, -0.8)):
        track.add(honk(seconds, tone), t, db(gain), pan)
    # After it: open air, with birds.
    track.add(birds(110, bar(2) + 1, 1.2, 1.2), bar(6) + 0.2, db(-34))
    track.add(birds(112, bar(3), 1.5, 1.5), bar(18), db(-35))
    # The split: the jam on the left, the birds on the right.
    left, right = fade(wide(206, 4 * BEAT), 0.02, 0.25), birds(115, 4 * BEAT, 0.05, 0.25)
    left[:, 1] *= 0.12
    right[:, 0] *= 0.12
    track.add(left, SPLIT, db(-1))
    track.add(right, SPLIT, db(-28))
    # Cars go past where the road wipes across, and over the new bridge.
    for t, start, gain, way in ((bar(8), 26.9, 3, 1), (bar(14), 64.0, 3, 1), (bar(16), 84.2, 3, 1), (bar(9, 2.6), 116.0, -1, -1)):
        x = noise[int((start - 1.2) * RATE):int((start + 1.2) * RATE)]
        loud = uniform_filter1d(band(x, 200, 4000)[:, 0] ** 2, int(0.12 * RATE))
        peak = int(loud.argmax())
        half = int(0.55 * RATE)
        x = x[max(0, peak - half):peak + half]
        w = np.hanning(len(x))[:, None] ** 1.5
        x = x * w / np.sqrt((x ** 2 * w).mean()) * 0.05
        move = np.linspace(-0.9, 0.9, len(x)) * way
        x = np.stack([x[:, 0] * np.cos((move + 1) * np.pi / 4), x[:, 1] * np.sin((move + 1) * np.pi / 4)], axis=1) * 1.41
        track.add(x, t - half / RATE, db(gain))
    return track.sound


# --- The game ---------------------------------------------------------------

# The recordings, levels and layers of app/src/audio/effects.ts, for the sounds the film needs.
SOUNDS = {
    "tool": [(("click_002", "click_003", "click_004", "click_005"), 0.43, 0, 1)],
    "choose": [(("select_001", "select_002"), 0.25, 0, 1)],
    "tick": [(("tick_001", "tick_002", "tick_004"), 0.13, 0, 1)],
    "roadStart": [(("impactWood_light_000", "impactWood_light_001", "impactWood_light_002"), 0.34, 0, 1)],
    "roadBuilt": [(("impactPlank_medium_000", "impactPlank_medium_001", "impactPlank_medium_002", "impactPlank_medium_003"), 0.45, 0, 1),
                  (("thump",), 0.42, 0, 1), (("footstep_concrete_000", "footstep_concrete_001"), 0.24, 0.018, 1)],
    "place": [(("impactWood_medium_000", "impactWood_medium_001", "impactWood_medium_002"), 0.52, 0, 1), (("thump",), 0.36, 0, 1.28), (("glass_002", "glass_003"), 0.13, 0.025, 1)],
    "demolish": [(("impactMining_000", "impactMining_001", "impactMining_002"), 0.46, 0, 1), (("thump",), 0.48, 0, 0.82)],
    "sign": [(("switch_002", "switch_004", "switch_005"), 0.4, 0, 1)],
    "look": [(("question_002",), 0.11, 0, 1)],
    "close": [(("latch",), 0.22, 0, 1)],
    "upgrade": [(("confirmation_001",), 0.23, 0, 1)],
}


@lru_cache(None)
def sample(name, speed=1):
    """A game sound that starts at its attack."""
    x = read(GAME / f"{name}.mp3")
    loud = np.abs(x).max(axis=1)
    x = x[max(0, int(np.argmax(loud > 0.12 * loud.max())) - 48):]
    return fade(rate(x, speed) if speed != 1 else x, 0.0005, 0.01)


# The game plays these over quiet music. Under a drum kit they need more.
OVER_MUSIC = {"tool": 7, "choose": 5, "tick": 6, "look": 10, "close": 8, "sign": 3, "place": 1, "demolish": 0, "roadStart": 5, "roadBuilt": 0, "upgrade": 1}


def cues(take):
    """When each click of a take happens in the film. Clicks with one name give the last one."""
    return {c["label"]: START[take] + c["frame"] / 60 for c in log(take)["cues"]}


def game():
    """The game's sounds, and when the loud ones land."""
    track, big = Track(), []

    def hit(name, t, gain=0.0, pan=0.0, turn=0, speed=1.0):
        if name in ("roadBuilt", "demolish"):
            big.append(t)
        for files, level, late, pitch in SOUNDS[name]:
            track.add(sample(files[turn % len(files)], pitch * speed), t + late, level * db(gain + OVER_MUSIC[name]), pan)

    hit("look", cues("noor-late")["pick"], 5)
    edit = cues("redraw")
    hit("tool", edit["bulldoze"], -2, 0.1)
    hit("demolish", edit["home 1"], 2, 0.1)
    hit("demolish", edit["home 2"], 2, -0.1, 1)
    hit("tool", edit["layouts"], 1, 0, 1)
    hit("choose", edit["roundabout"], 2)
    hit("tick", bar(5, 2), 6)
    # The build is the loudest moment. The sign and its plate follow it down.
    hit("roadBuilt", bar(6), 5.5)
    hit("place", bar(6) + 0.29, 2, 0, 1)
    hit("close", bar(6, 0.32) + 0.2, 3)

    bridge = cues("bridge")
    hit("roadStart", bridge["start"], 1, -0.35)
    for i, t in enumerate(np.arange(bridge["start"] + 0.2, bridge["built"] - 0.08, 0.139)):
        hit("tick", t, 3, -0.3 + 0.09 * i, i, 1 + 0.025 * i)
    hit("roadBuilt", bridge["built"], 3, 0.3, 1)
    hit("tool", bridge["reshape"], -4, 0, 2)
    hit("roadStart", bridge["grab"], 0, 0, 1)
    for i, t in enumerate(np.arange(bridge["grab"] + 0.15, bridge["reshaped"] - 0.1, 0.139)):
        hit("tick", t, 2, 0, i, 1.1 + 0.03 * i)
    hit("roadBuilt", bridge["reshaped"], 3, 0, 2)

    bus = cues("bus")
    hit("roadBuilt", bus["widen"], 3, 0, 3)
    hit("place", bus["widen"] + 0.07, -3, 0, 2)
    hit("tool", bus["bus lane"], 1, 0, 3)
    hit("sign", bus["one way"], 2, 0.2)
    hit("sign", bus["other way"], 2, -0.2, 1)
    for i in (1, 2, 3):
        hit("sign", bar(12, i), 1.5, 0.35, i, 1 + 0.06 * i)
    for i in range(4):
        hit("tool", bar(13, i), 4, 0, i, 1 + 0.05 * i)

    hit("look", cues("memory")["pick"], 5)
    last = -1
    for i, c in enumerate(c for c in log("leaf")["cues"] if c["label"] == "turn"):
        if c["frame"] / 60 - last > 0.075:
            last = c["frame"] / 60
            hit("tick", START["leaf"] + last, 3, 0, i, 0.9 + 0.01 * i)
    hit("roadStart", cues("leaf")["set down"], 3, 0, 2)
    hit("roadBuilt", cues("leaf")["build"], 5, 0, 1, 0.9)

    hit("look", cues("noor-on-time")["pick"], 5)
    hit("upgrade", START["noor-on-time"] + log("noor-on-time")["find"]["on time."][-1]["frame"] / 60, 3)
    hit("close", SPLIT + 0.1 + 0.14, 2, -0.6)
    hit("close", SPLIT + BEAT + 0.14, 5, 0.6)
    hit("place", END + 0.3, -3, 0, 2)
    hit("sign", END + 0.84, 1)
    return track.sound, big


# --- Together ---------------------------------------------------------------

def duck(times):
    """Hold the music back a little while a build lands."""
    level = np.zeros(N)
    t = np.arange(N) / RATE
    for at, depth in times:
        level = np.minimum(level, -depth * np.interp(t, [at - 0.03, at - 0.004, at + 0.07, at + 0.34], [0, 1, 1, 0]))
    return db(level)[:, None]


def limit(x, ceiling):
    """Turn down short peaks, looking at the wave between samples too."""
    high = np.abs(resample_poly(x, 4, 1, axis=0)).max(axis=1)
    peak = high[:4 * len(x)].reshape(-1, 4).max(axis=1)
    need = np.minimum(1, ceiling / np.maximum(peak, 1e-9))
    look = int(0.004 * RATE)
    hold = -maximum_filter1d(-need, 2 * look + 1)
    back = np.empty_like(hold)
    g, up = 1.0, 1 - np.exp(-1 / (0.09 * RATE))
    for i, h in enumerate(hold):
        g = h if h < g else g + (h - g) * up
        back[i] = g
    return x * np.minimum(uniform_filter1d(back, look), need)[:, None]


def loudness(x):
    path = WORK / "audio/measure.wav"
    wavfile.write(path, RATE, x.astype(np.float32))
    said = subprocess.run(["ffmpeg", "-nostats", "-i", str(path), "-af", "ebur128=peak=true", "-f", "null", "-"], capture_output=True, text=True).stderr
    end = said[said.rindex("Summary:"):]
    pick = lambda word: float(end.split(word)[1].split()[0])
    return pick("I:"), pick("Peak:")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--out", required=True)
    parser.add_argument("--stems")
    a = parser.parse_args()
    sounds, big = game()
    parts = {"street": street(), "game": sounds}
    parts["music"] = music() * db(-1.5) * duck([(t, 5 if abs(t - bar(6)) < 0.01 else 3) for t in big])
    ends = np.interp(np.arange(N) / RATE, [0, 59.6, 59.95], [1, 1, 0])[:, None]
    mix = sum(parts.values()) * ends
    if a.stems:
        Path(a.stems).mkdir(parents=True, exist_ok=True)
        for name, x in parts.items():
            wavfile.write(f"{a.stems}/{name}.wav", RATE, x.astype(np.float32))
            print(name, "%.1f LUFS, peak %.1f dB" % loudness(x))
    gain = 0.0
    for _ in range(3):
        done = limit(mix * db(gain), db(-1.6))
        gain += -14.5 - loudness(done)[0]
    done = limit(mix * db(gain), db(-1.6))
    print("mix %.1f LUFS, peak %.1f dB" % loudness(done), "gain %.1f dB" % gain)
    wavfile.write(a.out, RATE, (np.clip(done, -1, 1) * (2 ** 31 - 1)).astype(np.int32))


if __name__ == "__main__":
    main()
