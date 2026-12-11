# Roadwright: notes for agents

Roadwright is a traffic game for the browser. The player lays out roads and
places buildings; every car is a person who picks a route from what they
remember of the roads. Read `README.md` for how to run it and `plan.md` for
what comes next.

## Layout

- `sim`: the simulation, in Rust. Roads (`graph.rs`), the road tool
  (`editor.rs`), cars (`world.rs`, `idm.rs`), junction rules
  (`junction.rs`), routes (`route.rs`), the town (`town.rs`).
- `wasm`: the bindings that the browser calls.
- `app`: the game in the browser. TypeScript, Vite and PixiJS.
- `tools/browser-check.mjs`: plays the game in headless Chrome, and takes
  screenshots when asked.
- `tuning`: the numbers the game is tuned by, which the admin panel
  (`app/admin.html`) changes.

## Rules

- Keep the road graph editable at runtime. Do not cache per-junction data
  that an edit would make stale; work it out when asked.
- Road building is the heart of the game. Judge editor work by how it feels
  to use, not only by whether it works. Research how other games do a tool
  before designing it. Read `docs/trafficity-lessons.md` for the mistakes
  players disliked in a game close to this one.
- Write a test first when a change has a rule that can be tested.
- Write comments and docs in plain, simple English, like the code that is
  there.
- Do parallel work in git worktrees, one branch per step, and merge into
  `main` when the checks pass.
- The main checkout (`~/Sites/projects/roadwright`) always stays on `main`
  and belongs to the user. Never run `git switch` or `git checkout` there,
  and never edit files there. Before any change, make a worktree, such as
  `git worktree add ../roadwright-<name> -b <branch> main`, and work only
  inside it. Tell every helper agent you start the worktree path to use.

## Before a commit

1. Run `/simplify` on the change and apply what it finds.
2. Run `scripts/check.sh`, which runs the checks CI runs, and fix every
   failure.

3. For a change that shows on screen, run the browser check from
   `README.md` with `shots` and look at the screenshots. Always run
   browser tests with the sound off: start Chrome with `--mute-audio`, or
   set `roadwright-muted` to `1` in local storage before the game loads.

Commit messages are one plain sentence, such as "Add one-way roads to the
road tool". Add no `Co-Authored-By` line and no "Generated with" line.
