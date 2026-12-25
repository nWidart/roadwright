# Hosting Roadwright

The browser game runs from `app/dist` at `https://play.playroadwright.com/`.
The marketing site runs from `app/dist-site` at `https://playroadwright.com/`.
Both are static. The simulation runs on the player’s device and local play works
without a Supabase project.

## Marketing website

Run `bun run --cwd app build` to build both directories. The build also puts
a copy of the game at `/previous/` on the main domain for players with old saves.
The game’s offline cache contains no marketing assets. Use `bun run --cwd app site:dev`
for layout work and `bun run --cwd app site:preview` after a full build to test recovery.

The site build reads the level 100 demo town with the local WebAssembly bindings.
Only the map geometry and population go into the illustration. The night lighting
and traffic are drawn for the site. Gallery pictures are game captures with the
controls hidden. The mobile screenshots come from the iOS simulator and Android
emulator reviews of demo towns.

The site builds `/privacy/` and `/terms/` from the articles in
`app/public/privacy/index.html` and `app/public/terms/index.html`. Edit the policies
there so the game’s offline pages and existing store links stay in sync.
`/delete-account/` is a page of its own. Google Play and the Android app link to
it, so keep its address.

## Development posts

Create a Markdown file in [app/site/posts](../app/site/posts). The filename
becomes the address, so keep it stable once published. For example,
`bridge-previews.md` creates `/development/bridge-previews/`.

```markdown
---
title: See the bridge before you build
date: 2026-12-20
platform: web
label: v0.6.0
summary: See where the ramp climbs before you spend anything.
draft: true
---

## What changed

- Press **1**, **2** or **3** to switch levels while drawing.

![Ramps crossing the river](../../images/valley.webp)
```

Use lowercase letters, digits and hyphens in the filename. Choose `web`, `ios`
or `android` for the platform. The label can be a version or a short phrase
such as `Preview`. Development lists posts newest first and links each title to
the full article. Link to a filtered list with a URL such as `/development/#ios`.

Run `bun run --cwd app site:dev` and open `/development/` to preview drafts.
Remove `draft: true` when ready. The date sets the order. It does not schedule
publication. Drafts are excluded from the built site but remain visible in Git.

After merging to `main`, open **Actions → Release Web → Run workflow** on
`main`. Select **Publish only the website and posts using the current game release**.
Leave **Preview and test without publishing** checked for a test run. The workflow
finds the most recently published stable web release (`web-vX.Y.Z` or the older
`vX.Y.Z`), downloads its game archive and compares its service worker with the
live game. A missing archive or mismatch stops the run. Check the game deployment
before trying again. The site build copies that game to `/previous/` for recovery
and runs the site tests.

Complete the sign-in checks below before the first deployment. To publish, run
again with website-only selected and preview unchecked. This updates the entire
website at `playroadwright.com` without creating a tag or deploying the game.
The version bump has no effect in this mode.

## Releases

Each platform ships independently. [Release iOS](../ios/release/README.md)
and [Release Android](android-release.md) are separate manual workflows on
`main`. See [release versions and notes](release-notes.md)
for how each workflow selects changes and calculates its next version.

A push runs checks. To preview a game release, open **Actions → Release Web →
Run workflow** on `main`. Leave preview checked and website-only unchecked.
Review the notes in the run summary and wait for the build and smoke tests.
To publish, run again with the same bump and preview unchecked. The workflow
rebuilds the selected commit, creates a GitHub release tagged `web-vX.Y.Z` and
deploys the tested archives to Cloudflare Pages. If only deployment failed,
check that no newer release has gone live and rerun the failed jobs.

Each web release includes game and site archives, notes since the previous web
release and a cumulative web `CHANGELOG.md`. The web version continues from the
old `vX.Y.Z` tags. With `auto`, `fix:` bumps the patch version, `feat:` bumps the
minor version and a breaking change such as `feat(saves)!:` bumps the major
version. The largest change wins. Choose `patch`, `minor` or `major` to override
the bump. With `git-cliff` 2.14.2 installed, run `scripts/release-notes.sh web auto`
to preview the files in `target/` locally.

Use Conventional Commits for commits and PR titles. For example,
`fix(saves): keep the latest town`. Other supported types are `perf`, `refactor`,
`docs`, `test`, `ci`, `build`, `chore`, `style` and `revert`. CI checks the PR
title. Keep it as the subject when squashing and include a breaking change
marker there if needed. Run `git config core.hooksPath .githooks` in a fresh
clone to check subjects locally.

## Deployment

Both Cloudflare Pages projects use Direct Upload with production branch `main`.

- Keep `roadwright` on `playroadwright.com` and redirect www there.
  The game uses `roadwright-play` with the custom domain `play.playroadwright.com`.
  The `play` CNAME points to `roadwright-play.pages.dev`.
  The workflow publishes the game first and checks for its menu on the new
  domain before publishing the site. If this fails, fix the project or domain
  and rerun the deployment job for the same release.
- Set the GitHub Actions variable `CLOUDFLARE_ACCOUNT_ID` and secret
  `CLOUDFLARE_API_TOKEN` (Pages Edit for the hosting account). Keep DNS and account
  management credentials out of CI. The deployment job uses the `web` GitHub
  environment. Restrict it to `main`. Existing repository variables and secrets
  still work unless the environment overrides them.
  Keep the last GitHub Pages build available so players can export old towns.
- Use a dedicated Supabase project. Apply the SQL files in `supabase/migrations`
  once in order. The private towns bucket and its policies are part of the migration.
  Run `supabase/tests/access.sql` on a disposable instance to test access.
- Before switching, allow the exact Supabase Auth redirects
  `https://play.playroadwright.com/` and `https://playroadwright.com/previous/`.
  Set the Auth site URL to `https://play.playroadwright.com/` at cutover.
  Keep `https://playroadwright.com/` for sign-ins already in progress, and
  `https://roadwright.pages.dev/previous/` and `https://nwidart.github.io/roadwright/`
  for recovery on older hosts. Use a separate test project for localhost.
- Configure a Google web client in Supabase Auth. Register
  `https://PROJECT_REF.supabase.co/auth/v1/callback` with Google. Use only
  the OpenID, email and profile scopes. Keep the client secret in Supabase.
- After the release is live, open the links on the main menu and check the
  support address on both pages. In Google Auth Platform → Branding, use
  `https://playroadwright.com/`, `https://playroadwright.com/privacy/` and
  `https://playroadwright.com/terms/`. Keep the trailing slashes.
- Apple sign-in is optional. Configure a Services ID and the same callback,
  then set the GitHub Actions variable `APPLE_SIGN_IN` to `true`. Plan renewal
  of Apple's client secret before expiry.
- Once sign-in is ready, set GitHub Actions variables `SUPABASE_URL` and
  `SUPABASE_PUBLISHABLE_KEY`, set `CLOUD_SAVES_ENABLED` to `true` and release. For local builds copy `app/.env.example`
  to `app/.env.local`. Never use an admin or service role key in the browser.

## Moving towns

Browser storage belongs to the origin. No town moves automatically. Send
players to [Move a saved town](https://playroadwright.com/saves/) in their
original browser or installed app. The link opens `/previous/` on the same
host, so the existing library and Google session remain available. On the main
domain, `/sw.js` retires the old root game worker without deleting user data.
An installed copy may show the old menu once while online. Close and reopen
it after the update. Install the game from the new host for offline play.

Old `?play` and `?sandbox` bookmarks and pending sign-in callbacks stay on
the original origin. Shared seed, map and scenario links open the new host.
Test Google sign-in and restore on both hosts after the first deployment.

On the original browser, open **Load game** and sign in. Choose **Upload** for
each town to transfer, including the active town, named towns and copies. Wait
for **Local + cloud**. Sign in with the same account on the new site and use
**Restore**. The normal file checker validates the save and asks for a local
name. Open the copy and check it before removing anything. Settings, sandbox
sessions, unreadable recovery files and the active selection stay local.
Export and import JSON files if either site cannot connect.

New towns, copies and imported files created while signed in are saved locally
and queued for backup under that account. **Upload save** checks an exported
file before adding it. Existing local towns are never linked automatically.
Backups run on startup, when opening the library, every five minutes during
play and on reconnect.
**Sync now** retries pending writes. Each linked local copy has its own ID.
The client keeps the latest three revisions per copy and save format. A restore
creates an unlinked copy, so enable backup on that device too. No device
automatically replaces a local town. Stopping backup or deleting a local town
leaves existing cloud copies in place. Local towns remain visible after sign-out
on a shared computer.

The private object path is `towns/<user UUID>/<random UUID>.json`. Upload a
Roadwright JSON export (up to 50 MiB) with metadata `id`, `revision`, `title`,
`people`, `format` and `build`. The first four bytes of the base64-decoded
`game` are the little-endian save format. List revisions through the authenticated
`town_backups` RPC. Always validate downloaded files before opening them.
Run `scripts/check-cloud.sh` after the normal build to exercise backup and
restore against a simulated account.

## Native clients

Start with the [native app handoff](native-handoff.md) for the architecture, save contract and delivery checklist.

The `native` crate links the same Rust simulation directly into native libraries.
It exposes a seeded game, stepping, basic statistics and binary save and restore
through UniFFI. It does not include a renderer, editor, platform account UI or
store project. Native clients must preserve the JSON wrapper with camera, map,
designs and boarding information when exchanging saves with the web game.

On a Mac with Xcode and Rust, install the targets with
`rustup target add aarch64-apple-ios aarch64-apple-ios-sim`, then run
`scripts/native.sh`. This tests Swift on the host, generates sources under
`target/mobile` and builds device and simulator libraries under
`target/<target>/release`. For Kotlin and the Android libraries, see
[the Android guide](../android/README.md).

## Mac CI

The owner's Mac can offer a disposable macOS VM for CI. The host writes
the current Unix time to the repository variable `ROADWRIGHT_MAC_IDLE_AT`
while the runner is online and idle. It writes zero when busy. No GitHub
admin token goes into the workflow or VM.

Detect changes checks this signal once per run. Only the owner's first
attempt on this repository can use the VM. Forks, other authors, and
signals older than 90 seconds use GitHub-hosted Macs. Both Mac jobs use
the same selection and can queue behind one another on the single runner.

GitHub's Macs run the `xcode-27` image, so both kinds of Mac compile with
Xcode 27. When the VM moves to a new major Xcode, move the image name in
`ci.yml`, `release-ios.yml` and `scripts/mac-runner.sh` with it.

If the Mac sleeps after selection, cancel the waiting run and rerun it.
Even a retry of just the failed job uses GitHub. To disable local builds,
stop the host service and let the signal expire. Keep PR creation limited
to collaborators and review access before inviting anyone. Workflow
conditions alone cannot protect a runner from a modified workflow.

## Android CI

The `android` job runs on a GitHub Linux runner, so it never waits for a
Mac. It runs `scripts/android.sh` and `scripts/build-android.sh`, like
[the Android guide](../android/README.md) does by hand. It uploads the debug
app as the artifact `roadwright-android-debug`, kept for 7 days, so a
reviewer can install it. Each run signs the app with a new debug key, so
uninstall the last one first. Like the other platform jobs, it is skipped
when a change touches only docs or another platform. Add `android` to the
required checks in the branch rules by hand.
