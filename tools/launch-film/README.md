# Launch film

A 60-second film of Roadwright: 1920×1080, 60 frames a second, stereo. The
picture is the real game, played by a script and captured frame by frame.

| File | What it does |
| --- | --- |
| `rig.mjs` | Runs the game on a clock that waits for each frame, and saves it at 2560×1440 |
| `takes.mjs` | Plays and records every shot, with a log of clicks, steps and counts |
| `film.py` | Cuts the takes, and draws the captions, the signs and the credits |
| `sound.py` | Mixes the music, the street and the game's own sounds from the same logs |

## Build it

Build the simulation first (`bun install` and `bun run wasm` in `app/`).
Everything the film makes goes in `target/film`, which git ignores.

1. Make a Python 3 environment in `target/film/venv` with `numpy`, `scipy`,
   `opencv-python-headless` and `skia-python`. Install FFmpeg.
2. Put `Barlow-Medium.ttf` and `Barlow-SemiBold.ttf` in `target/film/fonts`.
3. Download the three recordings listed below to `target/film/audio/boulevard.mp3`,
   `target/film/audio/sfx/luilak.mp3` and `target/film/audio/sfx/street.ogg`.
4. Record, cut, mix and join:

```sh
bun tools/launch-film/takes.mjs
target/film/venv/bin/python tools/launch-film/film.py picture --out target/film/picture.mp4
target/film/venv/bin/python tools/launch-film/sound.py --out target/film/mix.wav
ffmpeg -i target/film/picture.mp4 -i target/film/mix.wav -c:v copy -c:a aac -b:a 320k \
  -movflags +faststart target/film/roadwright-launch-film.mp4
```

`takes.mjs` takes names, such as `story` or `bus`, to record only those. The
`story` take covers the jam, the edit and the next morning in one run. To save
time, record `story` in one shell and the rest in another, each with its own
`PORT`.

`film.py stills --at 13.9,51.8 --out target/film/stills` draws single frames.

## What is real, and what was added

- Every shot is the game in this repository, on towns that ship with it. The
  main story is one run of City Level 18. Only the edits on screen are made.
  The other shots each start from a fresh copy of a town.
- The counts come from the simulation. The jammed street holds 11 cars that
  want to turn left. The junction holds up 20 cars just before the roundabout
  is built and 3 about four seconds later in the film. At the same time next
  morning it holds up none. Other junctions in that town stay busy.
- Noor is late on day 3 and on time on day 4 in the same run.
- The traffic runs faster than the normal pace after the roundabout is built.
- The cloverleaf is built on open land in one town. The next shot is another
  region, Alderhaven, lined up so that its own cloverleaf takes over.
- The pointer, captions, click rings, panel highlights and the sign on the
  island were added. Some shots hide the tool bar and panels.

## Credits

- Music: “[Boulevard](https://freemusicarchive.org/music/beat-mekanik/single/boulevard-1/)”
  by JMHBM (Beat Mekanik), [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
  Edited: the film uses two passages joined at a bar line, with level changes.
  Post this credit, with both links, wherever the film is published.
- Car horn: “[Luilak Delft](https://commons.wikimedia.org/wiki/File:Luilak_Delft_-_2024-05-18.mp3)”
  by Vera de Kok, CC0. Cleaned and pitched to the music.
- Street and birds: “[Sunday in the city](https://commons.wikimedia.org/wiki/File:Sunday_in_the_city_street_noise1.ogg)”
  by cori (pdsounds.org), public domain.
- Tools and building: the game's own sounds, from Kenney (CC0) and made for
  Roadwright. See `app/public/sounds/CREDITS.txt`.
- Captions: Barlow by Jeremy Tribby, SIL Open Font License 1.1.
