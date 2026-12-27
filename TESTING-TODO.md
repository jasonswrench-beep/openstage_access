# What still needs a person or a real computer

- [x] Build it on Windows, pass its tests there, and open its window (December 26, 2026).
- [x] Repaired copies of 18 made-up Word files against the published file format: no repair added a fault (December 26,
      2026).
- [ ] Open the program on Windows with `OPEN ACCESS.bat` and go through one Word file from start to end.
- [x] Open repaired copies in Microsoft Word: 3 made-up files with 25 repairs all opened without an error (December 26,
      2026). Only one was opened with Word's alerts on, and it showed no repair prompt.
- [ ] Look at repaired copies in Word beside the originals. In that test a new heading took the heading style's colour and
      spacing but kept its line's own size, so levels can look alike. New lists were indented, and gaps made of empty
      lines shrank. Word was not seen to confirm the language repair.
- [ ] Use the window with NVDA or JAWS, and with Narrator.
- [ ] Windows high contrast themes, and 200 percent display scaling.
- [ ] Drop files and folders on the window, and close it with answers that are not saved.
- [ ] A folder on OneDrive, and one that can't be written to.
- [x] 50 real Word files, the first test in docs/testing-with-real-files.md (December 26, 2026). All 50 were checked, in 2
      to 5 seconds altogether. With every suggestion accepted, 49 copies were made, no words were lost, all 49 opened in
      LibreOffice, and 1,652 errors and warnings became 429. The originals did not change. It found wrong heading
      levels, which are corrected in openstage-a11y 0.4.1.
- [ ] Look at those 49 copies in Microsoft Word.
- [x] Old .doc files with Word itself: 18 real ones (December 26, 2026). Word converted 16. With every suggestion accepted,
      15 copies were saved and 469 errors and warnings became 74. The originals did not change, no hidden Word or
      temporary folder was left, and a Word that was already open was not touched. Word refused two, one of them made
      before Word 97. To try a folder: in `core`, `cargo run --example old_docs -- FOLDER FOLDER-FOR-COPIES`.
- [ ] Old .doc files in the window, and one with a password.
- [ ] The other two tests in docs/testing-with-real-files.md: Word's own checker, and the campus checkers (Ally,
      Panorama). PowerPoint files and web pages from real courses.
- [ ] The signed installer, on a computer that has never had the program. GitHub installs, opens and uninstalls an unsigned
      one for every pull request.
