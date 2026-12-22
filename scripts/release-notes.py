"""Generate one platform's release files from the local main history."""

import argparse
import json
import re
import subprocess
import time
from pathlib import Path
from tempfile import TemporaryDirectory
from typing import NamedTuple

# Approximate source boundary for build 2. See docs/release-notes.md.
IOS_NOTES_BASE = "375171b9e159e2c6c932896f1df36fe56e665af3"
PLATFORMS = {"web", "ios", "android"}
PLAYER_GROUPS = {"Features", "Fixes", "Performance"}
# The web files that shape what the phone apps ship: their sounds, their art
# and their starter town. This is mobile_web in ci.yml without
# - bunfig.toml and the test helpers: letter-towns.mjs, hamlet.mjs and layout.mjs,
# - what only the round trip compares the phones with: demand-survey,
#   overlay-bands, history, timetable and the playtests,
# - the map modules that the exporters load but never run: land, picking,
#   projection, solids, strips and vehicles.
MOBILE_WEB = {
    "app/package.json", "app/bun.lock",
    "app/package-lock.json",  # Before Bun.
    "app/src/audio/effects.ts", "app/src/audio/environment-sounds.ts",
    "app/src/audio/sample.ts", "app/src/audio/score-pieces.ts",
    "app/src/audio/score-sound.ts", "app/src/audio/street.ts",
    "app/src/map/architecture.ts", "app/src/map/asphalt.ts",
    "app/src/map/buildings.ts", "app/src/map/cars.ts",
    "app/src/map/draw.ts", "app/src/map/faces.ts",
    "app/src/map/fields.ts", "app/src/map/grass.ts", "app/src/map/lots.ts",
    "app/src/map/noise.ts", "app/src/map/roads.ts",
    "app/src/map/scenery.ts", "app/src/map/vehicle-body.ts", "app/src/map/water.ts",
    "app/src/theme.ts", "app/src/towns/file.ts",
    "app/src/transit/shelters.ts", "app/src/transit/stop-model.ts",
}


def run(*args):
    return subprocess.check_output(args, text=True)


def affects(path, platform):
    if path.endswith((".md", ".test.mjs")):
        return False
    if path in {"Cargo.toml", "Cargo.lock"} or path.startswith(("sim/", "tuning/", "supabase/")):
        return True
    if path in MOBILE_WEB or path.startswith("app/public/sounds/"):
        return True
    if platform == "web":
        return path.startswith(("app/", "wasm/")) and not path.startswith(("app/site/", "app/browser/", "app/test/"))
    # These exporters write the sounds, the art and the starter town of both apps.
    return path.startswith(("native/", "ios/art/", platform + "/")) or path in {
        "ios/audio.mjs", "ios/buildings.mjs", "ios/map-art.mjs", "ios/roundtrip.mjs",
    }


def scope_matches(scope, platform):
    scope = (scope or "").lower()
    if scope == "native":
        return platform != "web"
    return scope not in PLATFORMS or scope == platform


def included(commit, paths, platform):
    overrides = re.findall(r"^Release-Platforms:(.*)$", commit["raw_message"], re.M | re.I)
    if overrides:
        selected = {name.strip() for name in overrides[0].split(",")}
        if len(overrides) != 1 or not (selected <= PLATFORMS or selected == {"none"}):
            raise SystemExit(f"Invalid Release-Platforms in {commit['id']}")
        return platform in selected
    # Before release trailers, #111 used the traffic scope for iOS and web UI.
    if commit["id"] == "56f2616c5a8705251407c176d1a1cfc799f40b76":
        return platform in {"ios", "web"}
    if not scope_matches(commit["scope"], platform):
        return False
    if commit["scope"] in {"site", "tools"}:
        return False
    return commit["group"] in PLAYER_GROUPS and any(
        affects(path, platform) for path in paths
    )


class ReleaseTag(NamedTuple):
    name: str
    version: str
    build: int


def tags_for(platform):
    prefix = r"(?:web-)?v" if platform == "web" else platform + "-v"
    suffix = "" if platform == "web" else r"-b([1-9][0-9]*)"
    pattern = prefix + r"([0-9]+\.[0-9]+\.[0-9]+)" + suffix
    tags = {}
    for tag in run("git", "tag", "--merged", "HEAD").splitlines():
        if match := re.fullmatch(pattern, tag):
            sha = run("git", "rev-parse", tag + "^{commit}").strip()
            if sha in tags:
                raise SystemExit(f"Two {platform} releases on {sha}")
            tags[sha] = ReleaseTag(tag, match[1], int(match[2]) if suffix else 0)
    return tags


def history(platform, ios_base=IOS_NOTES_BASE):
    # Git-cliff normally picks one tag per commit. Several platforms can ship
    # the same commit, so use its parser and template but group releases here.
    tags = tags_for(platform)
    context = json.loads(run("git-cliff", "--context", "--tag-pattern", "^$"))
    commits = {c["id"]: c for entry in context for c in entry["commits"]}
    log = run("git", "log", "--first-parent", "--no-renames", "--name-only",
              "--format=%x00%H %ct")
    # Preserve the original unfiltered notes through the final legacy web tag.
    legacy = {sha for sha, tag in tags.items() if tag.name.startswith("v")}
    releases = []
    pending = []
    previous = None
    for record in reversed(log.split("\0")[1:]):
        header, *paths = record.splitlines()
        sha, timestamp = header.split()
        if platform == "ios" and not previous and sha == ios_base and sha not in tags:
            pending = []
            continue
        commit = commits.get(sha)
        if commit and (legacy or included(commit, paths, platform)):
            pending.append(commit)
        if sha in tags:
            legacy.discard(sha)
            previous = tags.pop(sha)
            releases.append({"version": previous.name, "timestamp": int(timestamp), "commits": pending})
            pending = []
    if tags:
        raise SystemExit("Platform tag outside first-parent history")
    if not pending:
        raise SystemExit(f"No changes to release for {platform}")
    return previous, pending, releases, context[0]


def next_version(platform, previous, bump, commits):
    if not previous and platform != "ios":
        return "0.1.0"
    major, minor, patch = map(int, previous.version.split(".")) if previous else (0, 1, 0)
    if bump == "auto":
        if any(c["breaking"] for c in commits):
            bump = "major"
        elif any(c["group"] == "Features" for c in commits):
            bump = "minor"
        else:
            bump = "patch"
    if bump == "major":
        return f"{major + 1}.0.0"
    if bump == "minor":
        return f"{major}.{minor + 1}.0"
    if bump == "patch":
        patch += 1
    return f"{major}.{minor}.{patch}"


def player_notes(platform, commits):
    lines = []
    for commit in reversed(commits):
        if commit["group"] not in PLAYER_GROUPS:
            continue
        # A trailer can add a technical entry with another platform's scope.
        if not scope_matches(commit["scope"], platform):
            continue
        message = re.sub(r" \(#[0-9]+\)$", "", commit["message"])
        line = "- " + message[:1].upper() + message[1:]
        if line not in lines and len("\n".join(lines + [line])) < 500:
            lines.append(line)
    return "\n".join(lines) or "Maintenance update."


def render(template, releases, *options):
    with TemporaryDirectory() as directory:
        path = Path(directory) / "context.json"
        path.write_text(json.dumps([{**template, **entry} for entry in releases]))
        return run("git-cliff", "--from-context", path, *options)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("platform", choices=sorted(PLATFORMS))
    parser.add_argument("bump", choices=["auto", "patch", "minor", "major", "build"])
    parser.add_argument("build", nargs="?")
    args = parser.parse_args()
    if args.platform == "web" and (args.build is not None or args.bump == "build"):
        parser.error("Build numbers apply only to mobile releases")
    if args.build is not None and not re.fullmatch("[1-9][0-9]*", args.build):
        parser.error("Expected a positive build number")
    if run("git", "rev-parse", "--is-shallow-repository").strip() == "true":
        parser.error("Fetch the full history and tags before generating notes")

    previous, pending, releases, template = history(args.platform)
    version = next_version(args.platform, previous, args.bump, pending)
    tag = f"{args.platform}-v{version}"
    if args.platform != "web":
        last = previous.build if previous else (2 if args.platform == "ios" else 0)
        build = int(args.build) if args.build else last + 1
        if build <= last:
            parser.error(f"Build must be greater than {last}")
        tag += f"-b{build}"
    if run("git", "tag", "--list", tag):
        parser.error(f"Already released {tag}")

    current = {"version": tag, "timestamp": int(time.time()), "commits": pending}
    notes = render(template, [current], "--strip", "header")
    changelog = render(template, [current, *reversed(releases)])
    target = Path("target")
    target.mkdir(exist_ok=True)
    for name, value in [("tag", tag), ("version", version), ("notes.md", notes),
                        ("CHANGELOG.md", changelog), ("player-notes.txt", player_notes(args.platform, pending))]:
        (target / name).write_text(value.rstrip() + "\n")
    print(notes)


if __name__ == "__main__":
    main()
