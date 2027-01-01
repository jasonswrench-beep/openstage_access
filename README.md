# OpenStage Access

Finds accessibility issues in Word, PowerPoint and HTML files, explains each one in plain words, and makes repaired
copies of Word and PowerPoint files. It's for anyone who puts course materials online and needs them to work for every student.

Part of the OpenStage suite. Free and open source under the Apache License 2.0.

**Everything happens on your computer.** Files are never sent anywhere, and the program makes no network calls. Your
originals are never changed: a repaired copy is saved beside the original under a new name.

## What it does today (0.1.0, not released yet)

- **Checks** `.docx`, `.pptx`, `.html` and `.htm` files with the suite's own rules
  ([A11Y-1](https://github.com/jasonswrench-beep/openstage-core/blob/main/specs/a11y/A11Y-1.md), which follow WCAG 2.1
  AA). Each issue is an error or a warning, with where it is, why it matters, its WCAG criterion and its Section 508
  reference. What only a person can judge is listed as a manual check. What could not be checked is said too.
- **Reads older `.doc` files** on Windows when Microsoft Word is on the computer. Word makes a `.docx` of a temporary
  copy, hidden, and Access checks that. The `.doc` itself is never changed, and a repaired copy is saved as `.docx`.
  On a Mac, save a `.doc` as `.docx` first. Older `.ppt` files have to be saved as `.pptx` first.
- **Shows** the part of the file each issue is about: the picture, or the words around it.
- **Repairs Word and PowerPoint files**, in three ways:
  - *By itself*: repairs with one right answer, such as the document's title and language.
  - *With your OK*: you see the text now and after the repair, and accept it, change it or leave it. Issues of one
    kind, or every suggestion in a file, can be accepted together once you have seen them.
  - *In your words*: descriptions of pictures, and titles for slides that have none or that share one, which a program can't write for you.
    A picture can be marked as decorative instead.
- **Reports only** for HTML files. Repairs for those come later.
- **Checks whole folders** without anyone watching: every file in the folder and the folders inside it, repaired
  copies if you ask for them (with or without every suggestion accepted), and reports with a summary table, saved in a
  folder named "Accessibility reports".
- **Reports** as a web page (HTML), PDF, spreadsheet (CSV) or JSON. The web page and the PDF are accessible
  themselves.

The numbers are Access's own counts. Other checkers count in other ways, so their scores will differ.

## Keys

| Keys | What they do |
| --- | --- |
| Ctrl+O | Add files |
| Ctrl+Shift+O | Check a folder |
| F6, Shift+F6 | Go to the next or the previous panel |
| Up, Down, Home, End, or a letter | Move in the list of files or issues |
| Ctrl+S | Save a repaired copy |
| Ctrl+E | Save a report |
| F5 | Check the file again |

On a Mac, press Command where the table says Ctrl. Command+R also checks the file again. Some Mac keyboards need the Fn key
held down for F5 and F6.

## Opening it from this folder

The Mac app is built by GitHub, for Apple silicon and macOS 13 or later; [docs/releasing.md](docs/releasing.md) says how.

It has no installer yet. On Windows, with [Node.js](https://nodejs.org) (LTS) and [Rust](https://rustup.rs) installed,
double-click `OPEN ACCESS.bat`. The first time takes a few minutes, because it builds the program.
`RUN TESTS.bat` runs the tests.
