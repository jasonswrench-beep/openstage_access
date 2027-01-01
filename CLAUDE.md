# OpenStage Access

A desktop program in the OpenStage suite that finds accessibility issues in Word, PowerPoint and HTML files, and
repairs Word and PowerPoint files. For Windows and for Macs with Apple silicon. Apache 2.0. The specification is the author's "OpenStage Access
Specification" (December 7, 2026). The first release checks all three kinds of file and repairs Word and PowerPoint.

## Layout

- `core/`: Rust, everything but the window. `files.rs` finds files and names copies, `session.rs` is the list of files
  with each one's decisions (every call the window makes goes through `call`), `views.rs` is what the window is told,
  and `report.rs` writes the reports. `word.rs` (Windows only) has the computer's own Word make a
  .docx of an old .doc. The checks and repairs themselves are `openstage-a11y`, and the PDF writer is `openstage-pdf`,
  both from openstage-core.
- `app/`: the Tauri program. `src/main.ts` is the window, `src/detail.ts` the chosen issue, `src/words.ts` the
  sentences (tested apart from the page), `src/listbox.ts` the lists, `src/dom.ts` small helpers. Plain TypeScript,
  no framework, bundled by esbuild. `src-tauri/` has the file boxes, opening files, and nothing else.
- `npm run preview` in `app/` shows the window in a browser with the real checks behind it. The file boxes choose what
  is in `samples/`, which is never committed.
- `tools/build-installer.mjs` makes the program (`--program`) and the installer; `docs/releasing.md` is how a release is
  made, and `docs/testing-with-real-files.md` what is tested first.
- `.github/workflows/mac.yml` builds the Mac app and tries it on a GitHub Mac with `app/mac/check.swift`. What is different on
  a Mac is in `app/src-tauri/tauri.macos.conf.json`, `mac_menu` in `lib.rs`, and `keysFor` and `pressed` in `words.ts`.
- `branding/` is the author's artwork (December 2026). `app/web/logo.svg` and `app/src-tauri/icons/` are made from it.

## Rules

- **The original is never changed.** A repaired copy goes beside it under a name that is not taken. Nothing is
  overwritten, ever: `write_new` in `files.rs` is the only way a file is written.
- **Nothing leaves the computer.** No network calls. The page's content policy names its own files only.
- **The page never names a file's path.** The Rust side keeps the paths; the page sends a file's number. A new command
  needs a permission in `capabilities/default.json`; `page.test.ts` compares the two.
- **A person decides.** Only repairs with one right answer are chosen beforehand. Everything else waits for an answer,
  shown before and after, or for a whole folder when the person chose that. A description of a picture is never made up.
- **Honest numbers.** Counts are Access's own. Say what was not checked. Never claim a file is fully accessible, and
  never imitate another checker's score.
- **A new check or repair is made in openstage-core first**, so the other tools get it too. `CORE-REQUESTS.md` lists
  what is wanted from it.
- **Plain words**, and no jargon a faculty member would need to look up. No long dashes.
- **Wording**: no comparison with named products. Word and PowerPoint are named as the kinds of file they are.
- **Accessibility of the window itself**: everything works by keyboard and with a screen reader, focus is always
  visible and goes somewhere sensible after each action, the status line says what happened, and no state is shown by
  colour alone. The suite's look is `app/src/openstage-ui.css`, an unchanged copy of the master in OpenStage Author's
  `design/`; Access's own colours are in `app/src/app.css` and `colors.test.ts` measures them.
- **No real person's files in the repository.** Tests make their own. Faculty files can hold student information.
- **Licences**: permissive dependencies only (MIT, BSD, Apache 2.0, ISC). Record what is adopted in `NOTICE`.
- **The version** is in four files, and `page.test.ts` fails when they differ.

## Commits and releases (the author's standing rules)

- Every commit is authored and committed as
  `jasonswrench-beep <324576087+jasonswrench-beep@users.noreply.github.com>`. Check `git config user.name` and
  `user.email` first.
- No attribution lines: no `Co-Authored-By:` and no "Generated with Claude Code", in commits, tags, pull requests or
  release notes.
- An installer is built and signed only from a tagged commit with nothing uncommitted.
- The suite's signing standard is the author's `SIGNING.md`, in the folder above their repositories. Read it before any
  release. The author starts the signed build, never Claude, and the file that does it stays out of this repository.

## Names OpenStage Hub expects

Program file `openstage-access.exe`, the NSIS quiet switch `/P`, signer "Jason Wrench".
On a Mac: identifier `com.openstageauthor.access`, and `OpenStage-Access-<version>-mac-apple-silicon.dmg`.
