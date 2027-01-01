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
- [x] The window at 200 and 400 percent, in high contrast colours and by keyboard alone, in a browser (December 26, 2026).
      Moving in the list of files at 200 percent scrolled the chosen file out of sight; that is corrected.
- [ ] The same on Windows, with one of its contrast themes and 200 percent display scaling.
- [ ] Drop files and folders on the window, and close it with answers that are not saved.
- [ ] A folder on OneDrive, and one that can't be written to.
- [x] 50 real Word files, the first test in docs/testing-with-real-files.md (December 26, 2026). All 50 were checked, in 2
      to 5 seconds altogether. With every suggestion accepted, 49 copies were made, no words were lost, all 49 opened in
      LibreOffice, and 1,656 errors and warnings became 442. The originals did not change. Every pair was compared, words
      and pages. It found wrong heading levels, long numbered headings passed over, first rows that do not name the
      columns, and forms that lost their empty rows; all are corrected in openstage-a11y 0.4.1 to 0.4.3. A
      quiz that filled exactly two pages went on to a third, and now keeps to its two.
- [x] The same 50 files after the Panorama test below, with openstage-a11y 0.4.4 (December 27, 2026): 1,542 errors and warnings
      became 362 (outlines are now one issue each, so there are fewer to begin with). Every typed number shows as it did. Eight
      of the 49 copies have one or two pages more or fewer.
- [ ] Look at those 49 copies in Microsoft Word.
- [x] Old .doc files with Word itself: 18 real ones (December 26, 2026). Word converted 16. With every suggestion accepted,
      15 copies were saved and 469 errors and warnings became 74. The originals did not change, no hidden Word or
      temporary folder was left, and a Word that was already open was not touched. Word refused two, both made
      before Word 2000. To try a folder: in `core`, `cargo run --example old_docs -- FOLDER FOLDER-FOR-COPIES`.
- [ ] Old .doc files in the window, one with a password, and one that was downloaded.
- [x] Five repaired files in YuJa Panorama, by the author (December 27, 2026), with openstage-a11y 0.4.3. One reached 100 and one
      98. The others kept their scores: outlines of several levels were only partly made lists, tables had no caption
      that Panorama saw, and pictures had no description. The first two are corrected in 0.4.4, and Access now asks for the
      descriptions before it saves.
- [x] The same five files in Panorama again with 0.4.4 (December 27, 2026): 93 issues at first, now 7. Files 1 to 3 reached 100.
      Files 4 and 5 wait for one table caption and six picture descriptions, which only the author can write. The page
      previews showed that a page break before an outline number was lost, and that a table lost its top line with its title
      row; both are corrected.
- [ ] Files 4 and 5 in Panorama with the author's own caption and descriptions. The five files in Ally. Word's own checker.
- [x] 40 PowerPoint files and 40 web pages from real courses (December 26, 2026). All were checked. Slides with no title
      and pictures with no description were counted a second way for the slides, and the numbers agreed. Drawings made of
      many shapes gave a finding for each shape; now one group is one finding. The largest, 200 slides, took 3.5 seconds.
- [x] 85 PowerPoint files from real courses (December 28, 2026), repaired with openstage-a11y 0.5.0 and every suggestion
      accepted. 84 copies were made; errors and warnings went from 4,138 to 2,693, and no file got a new kind of issue.
      2,708 slides were compared before and after in LibreOffice: the rest of the words stayed, and slides changed only
      where a list, a title, a colour or a size was repaired. A file with thousands of shapes on each slide never finished
      its check; it now takes 7 seconds, and Access says that it is too large to repair.
- [x] Five of them in YuJa Panorama, before and after repair, by the author (December 29, 2026): 54 flags at first, then 33.
      Left were titles read last, contrast over pictures, numbered lines in boxes of their own, a title and a picture
      description that only the author can write. All but the last two are corrected in the engine since.
- [x] The 85 files again with those corrections (December 29, 2026): 4,888 errors and warnings, with the new checks, to 3,130.
      452 slides whose reading order changed look the same in LibreOffice. The largest file could not be compared.
      Accepting every suggestion can give two slides one title, since the words come from the slide; the offer says so.
- [x] The five repaired files opened in PowerPoint (December 29, 2026): no repair message, and its own checker names only slides
      that share a title. Large list numbers touched their words; that is corrected.
- [x] The same five files in Panorama again (December 30, 2026): 100, 100, 99, 100, 100. The two flags left ask a person to
      check the reading order of slides 47 and 85 of file 3. Both have only a title and one picture, read in that order, as
      in the original.
- [ ] The signed installer, on a computer that has never had the program. GitHub installs, opens and uninstalls an unsigned
      one for every pull request.
- [ ] The signed Mac app on a real Mac: open the `.dmg`, go through one Word file and one presentation, drop files on the
      window, save beside a file in Documents, and open a copy in its program. GitHub tries an unsigned one for every change.
