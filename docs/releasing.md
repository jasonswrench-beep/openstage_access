# Making a release

The owner is asked first, every time. The rules behind these steps are in `CLAUDE.md` (Commits and releases): a release
is built and signed only from its tagged commit, with nothing uncommitted or untracked.

## Before the first release

- The tests in [testing-with-real-files.md](testing-with-real-files.md) are done, and `TESTING-TODO.md` says what is left.
- OpenStage Hub can only offer a release people can download, so the repository has to be public by then. That is the
  owner's decision.

## What signing needs (once per computer)

The same as every OpenStage tool: `signtool.exe` from the Windows SDK (10.0.22621 or later), Microsoft's signing
library, the .NET 8 runtime, 7-Zip, Python, and the Azure command line tool. The account's four settings
(`OPENSTAGE_SIGN_ENDPOINT`, `OPENSTAGE_SIGN_ACCOUNT`, `OPENSTAGE_SIGN_PROFILE` and `OPENSTAGE_SIGN_PUBLISHER`) come from
the environment and never go into the repository. `python tools/sign_windows.py --ready` says what is missing and signs
nothing. `tools/sign_windows.py` is the suite's shared copy, unchanged.

The signed build is started by the owner, never by Claude, with one file: `BUILD SIGNED OPENSTAGE ACCESS RELEASE.bat`. It
follows the suite's signing standard (`SIGNING.md`), which the owner keeps with the release files of every app. Neither
is in this repository, because they name the owner's folders and signing account. Access has no update key, so the file
asks for no password.

## Each release

1. Raise the version in `app/src-tauri/tauri.conf.json`, `app/src-tauri/Cargo.toml`, `core/Cargo.toml` and
   `app/package.json`, and in their lock files. The build stops if they differ.
2. Write the release notes in `docs/release-notes/<version>.md`, in plain words: what is new, what it does, who signed it
   and what has not been tried. A signed build stops if they are missing.
3. Run `RUN TESTS.bat`. Commit everything and get it onto `main`.
4. When the owner says so, tag that commit in the owner's main folder:
   `git tag -a v<version> -m "OpenStage Access <version>"`. Do not push the tag yet.
5. Check that no other signed build is running: each one signs the computer out of Azure when it ends, which would break
   the other. Run the release file with `CHECK` after its name. It checks the tools, the tag and the settings, and stops
   before signing in or building.
6. The owner double-clicks the release file and signs in to Azure when the browser opens. It checks out the newest version
   tag in a clean folder of its own, beside the main one, and runs `node tools/build-installer.mjs --sign` there. That
   stops at any problem: something uncommitted, the wrong tag, a program that names this computer's folders, an installer
   that would download something, or a program that is not signed and timestamped. The window ends with IT WORKED or IT DID
   NOT WORK and why, and gives the path of its log. The setup, `OpenStage-Access-<version>-Setup.exe`, and its
   `.sha256.txt` are kept in the owner's folder of release builds, under `access-v<version>`.
7. If something needs fixing, commit the fix and move the tag to it, but only while the tag has never been pushed. A
   pushed tag never moves: the fix gets a new version and a new tag.
8. Check the kept setup's signature and SHA-256 again. Install it, open it, repair one file, and uninstall it.
9. When the owner says so, push the tag, and make a draft release on it with the notes and the two files. It is published
   only when the owner says so.
10. Update the catalog in the OpenStage Hub repository, so Hub lists it.

`node tools/build-installer.mjs` without `--sign` builds the same installer, unsigned, for checking. It is not for
giving to people.

## The Mac

GitHub builds the Mac app, for Apple silicon and macOS 13 or later, with `.github/workflows/mac.yml`. It never publishes.

| What starts it | What it makes |
| --- | --- |
| A pull request, or a push to `main`, that changes the program | An unsigned build that is tried on the spot; only pictures of its window are kept |
| Actions > Mac app > Run workflow, tag box empty | A signed and notarized test `.dmg`, on the run's page |
| Pushing a version tag, or Run workflow with the tag typed in | The signed and notarized `.dmg` of that tag and its `.sha256`, on the tag's draft release |

The owner adds four secrets once, in the repository's Settings > Secrets and variables > Actions. They are the same as in
the suite's other apps: `APPLE_CERTIFICATE`, `APPLE_CERTIFICATE_PASSWORD`, `APPLE_ID` and `APPLE_PASSWORD`. Nobody else sets,
reads or prints them.

Make a test `.dmg` and open it on a real Mac before step 4, because a pushed tag never moves. Windows and Mac are released
together: both files come from the same tag, and the draft is published only when it holds both.
