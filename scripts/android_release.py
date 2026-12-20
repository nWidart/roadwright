"""Allocate Android build numbers and ship a single build through Play tracks."""

import json
import os
from pathlib import Path
import re
import subprocess
import sys

PACKAGE = "com.playroadwright.android"
API = f"https://androidpublisher.googleapis.com/androidpublisher/v3/applications/{PACKAGE}/edits"


def next_code(tags, floor="0"):
    codes = [int(floor)]
    if codes[0] < 0:
        raise ValueError("The previous versionCode must be nonnegative")
    for tag in tags:
        match = re.fullmatch(r"android-v\d+\.\d+\.\d+-b(\d+)", tag)
        if match:
            codes.append(int(match[1]))
    code = max(codes) + 1
    if code > 2_100_000_000:
        raise ValueError("Android versionCode limit reached")
    return code


def promotion(releases, code):
    for release in releases:
        if release["status"] == "completed" and release["versionCodes"] == [str(code)]:
            return release
    raise ValueError(f"Expected completed build {code} alone in a source release")


def check_destination(releases, code):
    for release in releases:
        if release["status"] != "completed" or any(int(v) >= code for v in release["versionCodes"]):
            raise ValueError("Destination has an unfinished release or an equal or newer build")


def publish(session, track, code):
    def request(method, url, **kwargs):
        response = session.request(method, url, timeout=300, **kwargs)
        response.raise_for_status()
        return response.json()

    edit = request("POST", API, json={})["id"]
    url = f"{API}/{edit}"

    def releases(name):
        return request("GET", f"{url}/tracks/{name}").get("releases", [])

    source, destination = {
        "internal": (None, "internal"),
        "closed": ("internal", "alpha"),
        "production": ("alpha", "production"),
    }[track]
    check_destination(releases(destination), code)
    if source is None:
        notes = Path("target/player-notes.txt").read_text().strip()
        if not 1 <= len(notes) <= 500:
            raise ValueError("Play needs release notes of 1 to 500 characters")
        media = url.replace("/androidpublisher/", "/upload/androidpublisher/")
        with Path("target/roadwright.aab").open("rb") as bundle:
            uploaded = request("POST", f"{media}/bundles?uploadType=media", data=bundle,
                               headers={"Content-Type": "application/octet-stream"})
        if int(uploaded["versionCode"]) != code:
            raise ValueError("Bundle versionCode differs from the tag")
        release = dict(status="completed", versionCodes=[str(code)],
                       releaseNotes=[dict(language="en-US", text=notes)])
    else:
        release = promotion(releases(source), code)
    request("PUT", f"{url}/tracks/{destination}", json=dict(track=destination, releases=[release]))
    request("POST", f"{url}:commit")


if __name__ == "__main__":
    if sys.argv[1:] == ["next"]:
        tags = subprocess.check_output(["git", "tag", "--list", "android-v*"], text=True)
        print(next_code(tags.splitlines(), os.getenv("ANDROID_VERSION_CODE_FLOOR") or "0"))
    else:
        from google.auth.transport.requests import AuthorizedSession
        from google.oauth2.service_account import Credentials

        _, track, build = sys.argv
        credentials = Credentials.from_service_account_info(
            json.loads(os.environ["PLAY_SERVICE_ACCOUNT_JSON"]),
            scopes=["https://www.googleapis.com/auth/androidpublisher"],
        )
        with AuthorizedSession(credentials) as session:
            publish(session, track, int(build))
