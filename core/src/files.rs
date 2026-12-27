// SPDX-License-Identifier: Apache-2.0
//! Finding the files to check in what a person chose, and naming and writing new ones without touching any that exist.

use std::collections::BTreeSet;
use std::io::Write;
use std::path::{Path, PathBuf};

/// The most files taken from one folder, and how deep it is read.
const MOST_FILES: usize = 10_000;
const DEEPEST: usize = 24;
/// What a repaired copy's name ends in, and the folder that a folder scan's reports go in.
pub const COPY_ENDING: &str = " - accessible";
pub const REPORT_FOLDER: &str = "Accessibility reports";

/// A kind of file that is checked.
pub fn kind(path: &Path) -> Option<&'static str> {
    match extension(path).as_str() {
        // The old kind is turned into a .docx in memory before it is checked.
        "docx" | "doc" => Some("docx"),
        "pptx" => Some("pptx"),
        "html" | "htm" => Some("html"),
        _ => None,
    }
}

/// Whether it is a Word file of the kind before 2007, which only Word itself can read well.
pub fn is_old(path: &Path) -> bool {
    extension(path) == "doc"
}

fn extension(path: &Path) -> String {
    path.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default()
}

/// Why a document of a kind that is not checked was left out, for the kinds a person would expect to see.
fn left_out(path: &Path) -> Option<&'static str> {
    match extension(path).as_str() {
        "pdf" => Some("PDF files (PDF Remediator checks these)"),
        "ppt" => Some("PowerPoint files in the older .ppt format (save them as .pptx first)"),
        "docm" | "pptm" | "dotx" | "potx" => Some("Word and PowerPoint files with macros, and templates"),
        "xls" | "xlsx" | "xlsm" => Some("Excel files"),
        "epub" => Some("EPUB books"),
        _ => None,
    }
}

#[derive(Debug, Default)]
pub struct Found {
    /// Each file, with the folder that was chosen when it came from one.
    pub files: Vec<(PathBuf, Option<PathBuf>)>,
    /// What was left out, in words, with how many.
    pub left_out: Vec<(String, usize)>,
}

/// The files to check among what was chosen: files as they are, and everything in folders, in the order of their names.
pub fn find(chosen: &[PathBuf]) -> Found {
    let mut found = Found::default();
    let mut left: Vec<(String, usize)> = Vec::new();
    let mut leave = |why: &str, n: usize| match left.iter_mut().find(|l| l.0 == why) {
        Some(l) => l.1 += n,
        None => left.push((why.to_string(), n)),
    };
    let mut seen = BTreeSet::new();
    for path in chosen {
        if !path.is_dir() {
            if kind(path).is_some() {
                if seen.insert(path.clone()) {
                    found.files.push((path.clone(), None));
                }
            } else {
                leave(left_out(path).unwrap_or("Files of a kind that is not checked"), 1);
            }
            continue;
        }
        let mut inside = Vec::new();
        let mut unread = 0;
        walk(path, 0, &mut inside, &mut unread);
        let names: BTreeSet<PathBuf> = inside.iter().cloned().collect();
        for file in inside {
            if kind(&file).is_none() {
                if let Some(why) = left_out(&file) {
                    leave(why, 1);
                }
            } else if originals_of(&file).iter().any(|o| names.contains(o)) {
                leave("Repaired copies whose originals are in the same folder", 1);
            } else if found.files.len() >= MOST_FILES {
                leave("Files past the first 10,000", 1);
            } else if seen.insert(file.clone()) {
                found.files.push((file, Some(path.clone())));
            }
        }
        if unread > 0 {
            leave("Folders that could not be opened", unread);
        }
    }
    found.left_out = left;
    found
}

fn walk(dir: &Path, depth: usize, out: &mut Vec<PathBuf>, unread: &mut usize) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        *unread += 1;
        return;
    };
    let mut entries: Vec<_> = entries.filter_map(Result::ok).collect();
    entries.sort_by_key(|e| e.file_name().to_string_lossy().to_lowercase());
    let mut folders = Vec::new();
    for e in entries {
        let name = e.file_name().to_string_lossy().into_owned();
        // Word keeps "~$name.docx" beside a file that is open. A link could lead out of the folder, or round in a circle.
        let Ok(t) = e.file_type() else { continue };
        if name.starts_with('.') || name.starts_with("~$") || t.is_symlink() {
            continue;
        }
        if t.is_dir() {
            if depth < DEEPEST && name != REPORT_FOLDER && name != "node_modules" {
                folders.push(e.path());
            }
        } else {
            out.push(e.path());
        }
    }
    for f in folders {
        walk(&f, depth + 1, out, unread);
    }
}

/// The name, without its ending and without the mark of a repaired copy: `Syllabus - accessible (2)` gives `Syllabus`.
fn plain_stem(path: &Path) -> String {
    let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let numbered = stem.strip_suffix(')').and_then(|s| s.rsplit_once(" (")).filter(|(_, n)| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit())).map(|(s, _)| s);
    let whole = stem.strip_suffix(COPY_ENDING).or_else(|| numbered.and_then(|s| s.strip_suffix(COPY_ENDING)));
    whole.filter(|s| !s.is_empty()).map(str::to_string).unwrap_or(stem)
}

/// What a repaired copy may have been made from, by its name: a file of its own kind, or an old .doc.
fn originals_of(path: &Path) -> Vec<PathBuf> {
    let stem = plain_stem(path);
    let Some(own) = path.extension().map(|e| e.to_string_lossy().into_owned()).filter(|_| path.file_stem().is_some_and(|s| s.to_string_lossy() != stem.as_str())) else { return Vec::new() };
    [own.as_str(), "doc", "DOC"].map(|e| path.with_file_name(format!("{stem}.{e}"))).into()
}

/// Writes a new file beside `path`, or in `folder`, named `<name><ending>.<extension>`, with a number after it when
/// that name is taken. A file that exists is never written over.
pub fn write_new(path: &Path, folder: Option<&Path>, ending: &str, extension: &str, bytes: &[u8]) -> Result<PathBuf, String> {
    let folder = folder.or(path.parent()).unwrap_or(Path::new(""));
    let stem = plain_stem(path);
    for n in 1..1000 {
        let number = if n == 1 { String::new() } else { format!(" ({n})") };
        let new = folder.join(format!("{stem}{ending}{number}.{extension}"));
        // `create_new` fails when the file exists, so nothing can slip in between the look and the writing.
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&new) {
            Ok(mut f) => {
                return match f.write_all(bytes).and_then(|()| f.sync_all()) {
                    Ok(()) => Ok(new),
                    Err(e) => {
                        drop(f);
                        // Half a file is worse than none, and this one is ours.
                        let _ = std::fs::remove_file(&new);
                        Err(cannot_write(folder, &e))
                    }
                };
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            // Windows answers "access denied" for a name that is a folder.
            Err(_) if new.exists() => {}
            Err(e) => return Err(cannot_write(folder, &e)),
        }
    }
    Err(format!("There are already a thousand copies of {stem} in {}.", folder.display()))
}

/// Whether Windows notes that a file came from the internet or by email. Word opens such a file in Protected View.
pub fn from_internet(path: &Path) -> bool {
    cfg!(windows) && std::fs::read(zone_of(path)).is_ok_and(|note| is_internet_zone(&String::from_utf8_lossy(&note)))
}

/// Gives a file that Access made the note that its original has, so that Word is as careful with it. Only the note
/// itself: where the original came from is left out. A disk that can't hold such a note had none on the original.
pub fn mark_from_internet(path: &Path) {
    if cfg!(windows) {
        let _ = std::fs::write(zone_of(path), "[ZoneTransfer]\r\nZoneId=3\r\n");
    }
}

/// Windows keeps the note in a second stream of the file.
fn zone_of(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(":Zone.Identifier");
    name.into()
}

/// Zone 3 is the internet and 4 the sites Windows restricts.
fn is_internet_zone(note: &str) -> bool {
    note.lines().filter_map(|l| l.trim().strip_prefix("ZoneId=")).any(|z| z.trim().parse::<u32>().is_ok_and(|z| z >= 3))
}

fn cannot_write(folder: &Path, e: &std::io::Error) -> String {
    let why = match e.kind() {
        std::io::ErrorKind::PermissionDenied => "you do not have permission to save there".to_string(),
        std::io::ErrorKind::NotFound => "the folder is no longer there".to_string(),
        std::io::ErrorKind::StorageFull => "the disk is full".to_string(),
        _ => e.to_string(),
    };
    format!("Nothing could be saved in {}: {why}.", folder.display())
}

/// Why a file could not be read, in words.
pub fn cannot_read(e: &std::io::Error) -> String {
    match e.kind() {
        std::io::ErrorKind::NotFound => "It is no longer there. It may have been moved or renamed.".into(),
        std::io::ErrorKind::PermissionDenied => "You do not have permission to open it, or another program is using it.".into(),
        // Windows: another program has the file open and shares it with no one.
        _ if cfg!(windows) && matches!(e.raw_os_error(), Some(32 | 33)) => "Another program is using it. Close it there and check again.".into(),
        _ => format!("It could not be read: {e}."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn touch(dir: &Path, name: &str) -> PathBuf {
        let p = dir.join(name);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, b"x").unwrap();
        p
    }

    #[test]
    fn a_folder_gives_its_files_and_says_what_was_left_out() {
        let t = tempfile::tempdir().unwrap();
        for n in ["b.docx", "A.DOCX", "sub/c.pptx", "sub/page.htm", "~$b.docx", ".hidden.docx", "old.doc", "one.pdf", "two.pdf", "notes.txt", "b - accessible.docx", "b - accessible (2).docx", "old - accessible.docx", "slides.ppt", "alone - accessible.docx", "Accessibility reports/x.html"] {
            touch(t.path(), n);
        }
        let f = find(&[t.path().to_path_buf()]);
        let names: Vec<String> = f.files.iter().map(|(p, _)| p.strip_prefix(t.path()).unwrap().to_string_lossy().replace('\\', "/")).collect();
        assert_eq!(names, ["A.DOCX", "alone - accessible.docx", "b.docx", "old.doc", "sub/c.pptx", "sub/page.htm"]);
        let count = |w: &str| f.left_out.iter().find(|l| l.0.contains(w)).map(|l| l.1);
        assert_eq!((count("PDF"), count(".ppt"), count("Repaired copies")), (Some(2), Some(1), Some(3)));
        assert_eq!(f.left_out.len(), 3, "a text file is not worth a word");
    }

    #[test]
    fn chosen_files_are_taken_once_and_others_are_named() {
        let t = tempfile::tempdir().unwrap();
        let a = touch(t.path(), "a.docx");
        let f = find(&[a.clone(), a, touch(t.path(), "b.txt")]);
        assert_eq!((f.files.len(), f.left_out.len()), (1, 1));
    }

    #[test]
    fn a_note_that_a_file_came_from_the_internet_is_read_and_passed_on() {
        assert!(is_internet_zone("[ZoneTransfer]\r\nZoneId=3\r\nHostUrl=https://example.org/"));
        assert!(is_internet_zone("ZoneId=4"));
        assert!(!is_internet_zone("[ZoneTransfer]\r\nZoneId=1\r\n") && !is_internet_zone(""));
        let t = tempfile::tempdir().unwrap();
        let a = touch(t.path(), "a.docx");
        assert!(!from_internet(&a));
        mark_from_internet(&a);
        assert_eq!(from_internet(&a), cfg!(windows));
        assert_eq!(std::fs::read(&a).unwrap(), b"x");
    }

    #[test]
    fn a_new_file_never_takes_the_place_of_another() {
        let t = tempfile::tempdir().unwrap();
        let a = touch(t.path(), "a.b.docx");
        let one = write_new(&a, None, COPY_ENDING, "docx", b"1").unwrap();
        let two = write_new(&a, None, COPY_ENDING, "docx", b"2").unwrap();
        // A copy of a copy is numbered; its name does not grow.
        let three = write_new(&one, None, COPY_ENDING, "docx", b"3").unwrap();
        let name = |p: &Path| p.file_name().unwrap().to_string_lossy().into_owned();
        assert_eq!([name(&one), name(&two), name(&three)], ["a.b - accessible.docx", "a.b - accessible (2).docx", "a.b - accessible (3).docx"]);
        assert_eq!((std::fs::read(&a).unwrap(), std::fs::read(&one).unwrap()), (b"x".to_vec(), b"1".to_vec()));
        assert!(write_new(&a, Some(&t.path().join("gone")), "", "docx", b"").unwrap_err().contains("no longer there"));
    }
}
