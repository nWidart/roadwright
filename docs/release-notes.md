# Release versions and notes

Run these commands from the repository root with Git, Python 3.9 or later
and git-cliff 2.14.2 on PATH. Use a full checkout of main with all tags.
Each command replaces the local files in `target/`. It does not create tags,
contact a store or publish anything.

```sh
scripts/release-notes.sh web auto
scripts/release-notes.sh ios build 3
scripts/release-notes.sh android auto
```

The arguments are `PLATFORM BUMP [BUILD]`. The old web workflow can still
call the script without arguments. That mode uses the original git-cliff
rules and writes a version with a leading `v`. Use the explicit form for
all new workflows.

| File in target | Contents |
| --- | --- |
| version | Marketing version, such as `0.7.0` |
| tag | Full tag, such as `web-v0.7.0`, `ios-v0.2.0-b3` or `android-v0.1.0-b1` |
| notes.md | GitHub release notes with scopes and commit references |
| player-notes.txt | Short player notes without scopes, hashes or trailing PR numbers |
| CHANGELOG.md | This release and earlier releases for this platform |

Stop on any error. Files from an earlier run may still be present.

## Choosing the version

Each platform starts after its last tag on the first-parent history of
main. A tag for another platform never resets that range. Releases with
no eligible changes fail, even for an explicit bump or a build-only run.

- Web counts earlier `vX.Y.Z` tags, including `v0.6.0`. Keep those tags. Their historical notes retain the original commit selection.
- iOS starts from version `0.1.0`, build 2. The build 2 snapshot matched
  the tracked iOS files at `375171b9` except for an export compliance
  entry in the plist. That commit was on main when the checkout was
  created. Use it only as a notes cutoff, not proof of the exact source
  or a reason to create a tag. On the first-parent history, skip changes
  through that commit before the first iOS tag. Without that ancestor,
  review all eligible earlier history. Later notes start after the last
  iOS tag. The cutoff also keeps old entries out of the cumulative file.
- Android starts at `0.1.0` on its first release. A new web history also
  starts at `0.1.0`.

After the initial version, `auto` picks the largest eligible change.
Breaking changes bump the major version, features bump the minor version
and other changes bump the patch version. Use `major`, `minor` or `patch`
to choose directly. On mobile, `build` keeps the marketing version.

For a preview, omit the build number to see the next number based on
Git history. For an upload, pass a positive decimal number greater than
the previous build. Check the store as well. A previous upload may have
succeeded without a Git tag. Save formats have their own versions.

## Selecting changes

Use a Conventional Commit subject for the squash commit. By default
`feat`, `fix` and `perf` count. Documentation, site and tools scopes,
Markdown files and internal work such as CI and tests stay out.

- Simulation, tuning, Cargo workspace files and Supabase affect all three.
- Web uses WASM and the app, excluding site, browser tests and unit tests.
- Both mobile apps use native code, the exporters under `ios/` that write
  their sounds, building and map art and starter town (`roundtrip.mjs`
  writes that one), and the web sources and assets listed in
  `scripts/release-notes.py`. That list is the `mobile_web` CI filter
  without the test helpers, what the round trip only compares with, and
  the map modules that no exporter runs.
- Other iOS and Android paths count for their respective apps.

The scopes `ios`, `android` and `web` restrict a change to that platform,
even when it touches shared files. The `native` scope excludes web.
These rules apply to version bumps, GitHub notes and changelogs. Use a
shared scope such as `roads` for changes that ship on several platforms.

A release trailer overrides both scope and path selection for technical
notes and version bumps. Player notes still omit other platforms' scopes.
Review the newest matching subjects before publishing. The script keeps
whole lines within 500 characters and uses a maintenance message if no
player-facing subject fits.

To override the selection, put one trailer in the final squash commit
body. Use a comma-separated list of platforms or `none` to skip all.
An override can include a maintenance change in the technical notes.
Use a neutral scope for player text intended for several platforms.

```text
fix(audio): keep music quiet after resuming

Release-Platforms: ios, android
```

Run `scripts/test-release.sh` to check the rules in a temporary repository.
