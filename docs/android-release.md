# Release Android

Use **Actions → Release Android → Run workflow** on `main`. Leave
`dry_run` on to see the Android version, changelog and player notes.
Preview does not use a signing key, reserve a build or contact Play.

Choose `auto` for the suggested bump, `patch`, `minor` or `major` to
choose a new version, or `build` to keep the current marketing version.
Turn off `dry_run` to run the Android checks and sign the bundle. Download
`roadwright.aab` from the run or its GitHub release. Android tags look
like `android-v0.1.0-b2`. They never take over GitHub's Latest label.

## Prepare signing

Limit both GitHub environments below to the `main` branch. In
`android-play`, set four environment secrets for the upload key.

- `ANDROID_KEYSTORE_BASE64` holds the base64-encoded keystore.
- `ANDROID_KEYSTORE_PASSWORD` opens the keystore.
- `ANDROID_KEY_ALIAS` selects the upload key.
- `ANDROID_KEY_PASSWORD` unlocks that key.

Keep a secure backup of the upload key. Gradle builds an unsigned bundle
with application ID `com.playroadwright.android`. Only the signing step
reads the key. Local builds still use the development ID and debug key.
Allow `com.playroadwright.android://auth/callback` in Supabase alongside
the development callback before testing sign-in.

The next versionCode is one higher than the largest Android build tag or
the repository variable `ANDROID_VERSION_CODE_FLOOR` (default 1),
whichever is higher. Set the floor to the highest code already used
outside this workflow. Keep tags even if a Play upload fails. The release
job and all promotions share one queue.

## Enable Play when the account is ready

Leave `PLAY_ENABLED` unset while waiting for approval. Create the app in
Play Console, enroll in Play App Signing and use the signed artifact for
the first manual upload. Complete the app setup, configure testers and
check that the default closed track is `alpha`. Enable the Google Play
Android Developer API and grant a service account testing access for this
app. In `android-play`, set secret `PLAY_SERVICE_ACCOUNT_JSON` to its JSON
key and variable `PLAY_ENABLED` to `true`. New releases then upload to
internal testing after the GitHub release exists. If upload fails, inspect
Play Console before retrying. To retry a failed upload, choose `internal`
in **Promote Android** with the original code. This uses `android-play`
and downloads the signed bundle and notes from the tagged GitHub release.
A new **Release Android** run uses a new code.

## Promote a tested build

Configure **required reviewers** on `android-production` and prevent
self-review before enabling promotions. Give this environment its own
`PLAY_SERVICE_ACCOUNT_JSON` with the necessary track permissions and set
its own `PLAY_ENABLED` to `true`. Keep both variables environment-scoped.

Run **Promote Android** on `main`, enter the numeric versionCode and
choose `closed` for internal to alpha, then later `production` for alpha
to production. Preview checks the tag only. For each move, turn off
`dry_run` and have a reviewer approve the job. The job checks the live
source track and copies its completed release and notes without rebuilding.
It refuses to replace an unfinished release or an equal or newer build.
Production requests full distribution, subject to Play review and publishing
settings. There is no staged rollout.

Run `python3 -B scripts/test-android-release.py` to check version allocation
and Play requests offline. These tests use fake responses.
