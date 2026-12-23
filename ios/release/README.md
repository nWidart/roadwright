# Release to TestFlight

Open **Actions → Release iOS → Run workflow** on `main`. Leave `dry_run`
checked to preview the version, GitHub notes and What to Test. This reads
Git history only. The preview build number is an estimate. Choose `auto`,
`patch`, `minor` or `major` to change the marketing version. Choose `build`
to keep the marketing version.

Run again with `dry_run` unchecked to publish. The workflow checks both
unsigned builds on a Mac, gets the next iOS build number from App Store
Connect (including uploads in progress), signs the production app and
verifies the exported IPA. It uploads the IPA to
[TestFlight](https://appstoreconnect.apple.com/apps/6849477390/testflight/ios)
and waits for processing.

The distribution job sets English What to Test, assigns Internal and
Friends, and submits for external beta review if needed. The summary
shows the external state. Waiting for review counts as a successful
submission. Friends may still need to wait for approval. The workflow
does not invite testers or submit to the public App Store.

After checking the notes, groups and beta states, the job creates a
GitHub release such as `ios-v0.1.0-b3` at the dispatched commit. It leaves
the latest web release in place. The `ios-notes` artifact contains only
the version, build, tag and text files. The IPA goes only to Apple.

## One-time setup

Restrict the GitHub environment `ios-testflight` to `main`. Set the
`IOS_TEAM_ID` variable to the ten-character Apple team ID. Add these
environment secrets.

| Secret | Value |
| --- | --- |
| `ASC_KEY_ID`, `ASC_ISSUER_ID` | Team API key ID and issuer ID for app 6849477390. Use a key with permission to upload and manage TestFlight and beta review. |
| `ASC_PRIVATE_KEY` | Raw contents of that key’s .p8 file, including header and footer. |
| `IOS_CERTIFICATE_BASE64` | Base64 of a password-protected .p12 with an Apple Distribution certificate and its private key. |
| `IOS_CERTIFICATE_PASSWORD` | Password for the .p12 file. |
| `IOS_PROFILE_BASE64` | Base64 of the matching App Store Connect provisioning profile for `com.playroadwright.ios`. |

Keep the Internal and Friends groups and beta review contact details
current. Allow `com.playroadwright.ios://auth/callback` in Supabase Auth.
Review the privacy manifest and export compliance flag when changing
data collection or cryptography. The current build uses system encryption
for networking, credentials and sign-in.

## Recovery

- For a failed distribution or GitHub release, choose **Re-run failed jobs**
  on the original run. This reuses the saved version, build and notes.
  Existing group assignments and review submissions are preserved.
- For an interrupted upload, check the exact version and build in TestFlight
  first. If Apple accepted it but the upload job failed, inspect the
  `ios-notes` artifact and finish that build manually or start a fresh run
  with a new number. Re-running all jobs can upload a second build.
- For an invalid binary or rejected beta, read Apple’s reason before
  retrying. Fix the issue through a PR. Use `build` for a replacement on
  the same released marketing version. Finish recovery before starting
  another iOS release.
- When GitHub has no free Mac, it cancels the waiting job after about 15
  minutes. Start a new run with `own_mac` checked. Both Mac jobs then run
  on the owner's Mac, each in a [virtual machine](../../docs/hosting.md#mac-ci)
  that is deleted afterwards, with the signing files in it. **Re-run failed
  jobs** still uses GitHub's Mac.
