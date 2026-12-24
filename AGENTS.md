# Roadwright: notes for agents

Roadwright is a traffic game for the browser. The player lays out roads and
places buildings; every car is a person who picks a route from what they
remember of the roads. Read `README.md` for how to run it and `plan.md` for
what comes next.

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

## Game design skills

Before you plan, design, build or review a change in one of these areas,
load the skill that fits from `.claude/skills`. Name it in the brief when
you hand the work to another agent. Skip this for a bug fix that changes no
design.

- Rules, goals and how systems affect each other: `game-mechanics`,
  `systems-design`, `game-design-philosophy`.
- Pay, costs, growth and the numbers in `tuning`: `game-balancing`.
- Tool bar, panels, guides and the road tool's feel: `game-ui-ux`,
  `game-accessibility`, `responsive-game-layout`.
- Start towns and made-up maps: `level-design`, `procedural-generation`.
- Reasons to keep playing, and playtests: `player-psychology`,
  `playtesting`.
- Drawing in PixiJS: `pixijs-rendering`. Sound: `game-audio-design`.

## Pull requests and releases

- Work on a branch for every change, including docs and hotfixes. For
  parallel work, use a separate git worktree and branch for each step.
- Open a pull request into `main`. Never push directly to `main` or bypass
  branch protection, even as an administrator.
- Merge through GitHub only after all required checks pass. A second
  reviewer is optional.
- Use Conventional Commits for commit subjects and PR titles, such as
  `feat(roads): add one-way roads to the road tool`. Add no `Co-Authored-By`
  line and no "Generated with" line.
- Merging runs CI. Publish only when a release is requested. Run **Release Web**
  on `main` to deploy the browser game or website. **Release iOS** and
  **Release Android** are separate manual workflows on `main`. Each platform
  has its own version and changelog. See [web releases](docs/hosting.md#releases)
  and [release versions and notes](docs/release-notes.md).

## Pull request artifacts

Publish artifacts when they help reviewers see or measure a change.
Docs-only and CI-only PRs need no artifacts. Use the GitHub CLI extension
`gh pr-artifact` directly or through the review scripts in `README.md`.
Inspect artifacts before publishing, refresh them after relevant changes
and report any upload failures. Never include personal saves or account data.

### Measured reviews

Use `tools/measured-review.mjs` as described in README for changes to
rendering speed (performance), traffic rules or balance (traffic), and save
formats or storage (saves). Publish all relevant reports. Mention failures
and untested paths. Keep performance runs separate from other heavy jobs.

### Visual reviews

For visible browser changes, prepare a visual review from the committed
branch with `scripts/visual-review.sh` (see README). Pick screenshots that
show the change. Include a short gameplay video for interactions. Explain
what to look for in the report. If capture or publication fails, say what
could not be shown.

## Before a commit

1. Run `scripts/check.sh`, which runs the checks CI runs, and fix every
   failure.
2. For a change that shows on screen, run the browser check from
   `README.md` with `shots` and look at the screenshots. Always run
   browser tests with the sound off: start Chrome with `--mute-audio`, or
   set `roadwright-muted` to `1` in local storage before the game loads.
   Keep iOS tests silent too. Simulators default to silent. Set
   `ROADWRIGHT_AUDIO=0` for device tests. Close each test app when done.

## Before a pull request

Run `/simplify` once on the whole change (`git merge-base origin/main HEAD`
to `HEAD`), apply what it finds, commit, and run `scripts/check.sh` again.
Do it after the last step is merged and before the final review, so the
review sees the simpler code. Builders working on one step of a change do
not run `/simplify`; the agent that opens the pull request does.

`/simplify` is a Claude Code command. In another agent, such as Codex, do not
search for it: use your own code simplification skill if you have one, or read
the whole diff yourself for repeated, needless or overly complex code.
