# Making a release

The owner is asked first, every time. The rules behind these steps are in `CLAUDE.md` (Commits and releases): a release
is built and signed only from its tagged commit, with nothing uncommitted or untracked.

## Before the first release

- `openstage-a11y` is named by a tag of openstage-core in `core/Cargo.toml`, not by a commit.
- The tests in [testing-with-real-files.md](testing-with-real-files.md) are done, and `TESTING-TODO.md` says what is left.
- OpenStage Hub can only offer a release people can download, so the repository has to be public by then. That is the
  owner's decision.

## What signing needs (once per computer)

The same as every OpenStage tool: `signtool.exe` from the Windows SDK (10.0.22621 or later), Microsoft's signing
library, the .NET 8 runtime, 7-Zip, Python, and a sign-in to the signing service (`az login`). The account's four
settings (`OPENSTAGE_SIGN_ENDPOINT`, `OPENSTAGE_SIGN_ACCOUNT`, `OPENSTAGE_SIGN_PROFILE` and `OPENSTAGE_SIGN_PUBLISHER`)
come from the environment and never go into the repository. `python tools/sign_windows.py --ready` says what is missing
and signs nothing. `tools/sign_windows.py` is the suite's shared copy, unchanged.

## Each release

1. Raise the version in `app/src-tauri/tauri.conf.json`, `app/src-tauri/Cargo.toml`, `core/Cargo.toml` and
   `app/package.json`, and in their lock files. The build stops if they differ.
2. Write the release notes in `docs/release-notes/<version>.md`, in plain words: what is new, what it does, who signed it
   and what has not been tried.
3. Run `RUN TESTS.bat`. Commit everything and push it to `main`.
4. Tag that commit: `git tag -a v<version> -m "OpenStage Access <version>"`. Do not push the tag yet.
5. In a PowerShell window with the signing settings set, run `node tools/build-installer.mjs --sign`. It stops at any
   problem: something uncommitted, the wrong tag, a program that names this computer's folders, an installer that would
   download something, or a program that is not signed and timestamped. It writes
   `app/src-tauri/target/release-files/OpenStage-Access-<version>-Setup.exe` and its `.sha256.txt`.
6. If something needs fixing, commit the fix and move the tag to it, but only while the tag has never been pushed.
7. Install it, open it, repair one file, and uninstall it.
8. Push the tag, and make a draft release on it with the notes and the two files. It is published only when the owner
   says so.
9. Update the catalog in the OpenStage Hub repository, so Hub lists it.

`node tools/build-installer.mjs` without `--sign` builds the same installer, unsigned, for checking. It is not for
giving to people.
