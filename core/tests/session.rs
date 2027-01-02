// SPDX-License-Identifier: Apache-2.0
//! A person's work from choosing files to the reports, on files made here.

mod make;

use make::{docx, page, picture, pptx, text_para};
use openstage_access_core::report::{Format, Made};
use openstage_access_core::session::{call, Shared};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

const BODY: &str = "Read chapter one before the first class and bring your questions about it to the discussion with the other students in your group.";

fn syllabus() -> Vec<u8> {
    let bold = |t: &str| format!("<w:p><w:r><w:rPr><w:b/><w:sz w:val=\"32\"/></w:rPr><w:t>{t}</w:t></w:r></w:p>");
    docx(&[text_para("Heading1", "Course <outline>"), bold("What to bring"), text_para("", BODY), bold("Grades"), text_para("", BODY), picture("rId9", "Picture 1", "")].concat())
}

fn put(dir: &Path, name: &str, bytes: &[u8]) -> PathBuf {
    let p = dir.join(name);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(&p, bytes).unwrap();
    p
}

fn ask(s: &Shared, name: &str, args: Value) -> Value {
    call(s, name, args).unwrap_or_else(|e| panic!("{name}: {e}"))
}

fn find(issues: &Value, rule: &str) -> u64 {
    issues["issues"].as_array().unwrap().iter().find(|i| i["rule"] == rule).unwrap_or_else(|| panic!("no {rule} in {issues:#}"))["index"].as_u64().unwrap()
}

fn names(dir: &Path) -> Vec<String> {
    let mut n: Vec<String> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    n.sort();
    n
}

#[test]
fn one_word_file_from_check_to_copy() {
    let t = tempfile::tempdir().unwrap();
    let path = put(t.path(), "Syllabus.docx", &syllabus());
    let s = Shared::default();
    assert_eq!(s.add(&[path.clone()])["added"], json!([1]));
    let f = ask(&s, "check", json!({ "id": 1 }));
    assert_eq!(f["state"], "checked");
    assert!(f["automatic"].as_u64().unwrap() >= 1, "{f:#}");
    let issues = ask(&s, "issues", json!({ "id": 1 }));

    // The picture is shown, and a description that says nothing is refused with the reason.
    let alt = find(&issues, "alt-missing");
    let shown = ask(&s, "context", json!({ "id": 1, "index": alt }));
    assert!(shown["picture"]["data"].as_str().unwrap().starts_with("data:image/png;base64,iVBOR"), "{shown:#}");
    let no = call(&s, "decide", json!({ "id": 1, "index": alt, "decision": { "is": "repair", "answer": "image" } })).unwrap_err();
    assert!(!no.is_empty());
    assert!(call(&s, "decide", json!({ "id": 1, "index": alt, "decision": { "is": "repair" } })).is_err(), "a description is needed");
    ask(&s, "decide", json!({ "id": 1, "index": alt, "decision": { "is": "repair", "answer": "A map of the campus" } }));

    // Both lines that look like headings are accepted at once.
    let like = ask(&s, "accept_like", json!({ "id": 1, "index": find(&issues, "heading-unmarked") }));
    assert_eq!(like["accepted"], 2);
    assert_eq!(like["issue"]["decision"]["is"], "repair");

    let saved = ask(&s, "save", json!({ "id": 1 }));
    assert_eq!(saved["copy"]["name"], "Syllabus - accessible.docx");
    assert_eq!(saved["upToDate"], true);
    assert_eq!(saved["copy"]["skipped"], json!([]));
    assert_eq!(saved["copy"]["counts"]["errors"], 0, "{saved:#}");
    assert_eq!(std::fs::read(&path).unwrap(), syllabus(), "the original is as it was");

    // A changed mind makes another copy, and the first stays.
    ask(&s, "decide", json!({ "id": 1, "index": alt, "decision": { "is": "leave" } }));
    assert_eq!(ask(&s, "save", json!({ "id": 1 }))["copy"]["name"], "Syllabus - accessible (2).docx");
    assert_eq!(names(t.path()), ["Syllabus - accessible (2).docx", "Syllabus - accessible.docx", "Syllabus.docx"]);
    let new = ask(&s, "open_copy", json!({ "id": 1 }));
    assert_eq!(ask(&s, "check", json!({ "id": new["id"] }))["counts"]["errors"], 1);
}

#[test]
fn a_file_that_changed_is_not_repaired_by_old_answers() {
    let t = tempfile::tempdir().unwrap();
    let path = put(t.path(), "a.docx", &syllabus());
    let s = Shared::default();
    s.add(&[path.clone()]);
    ask(&s, "check", json!({ "id": 1 }));
    let index = find(&ask(&s, "issues", json!({ "id": 1 })), "heading-unmarked");
    ask(&s, "accept_like", json!({ "id": 1, "index": index }));
    std::fs::write(&path, docx(&[text_para("Heading1", "Course outline"), text_para("", BODY)].concat())).unwrap();
    for name in ["save", "context"] {
        assert!(call(&s, name, json!({ "id": 1, "index": index })).unwrap_err().contains("changed"));
    }
    assert_eq!(names(t.path()), ["a.docx"]);
    ask(&s, "check", json!({ "id": 1 }));
    assert_eq!(s.lock().files[0].decisions.len(), 0);
    std::fs::remove_file(&path).unwrap();
    assert!(ask(&s, "check", json!({ "id": 1 }))["problem"].as_str().unwrap().contains("no longer there"));
}

#[test]
fn files_that_cannot_be_repaired_or_read_say_why() {
    let t = tempfile::tempdir().unwrap();
    let s = Shared::default();
    s.add(&[put(t.path(), "deck.pptx", &pptx()), put(t.path(), "page.html", &page()), put(t.path(), "broken.docx", b"not a zip")]);
    let deck = ask(&s, "check", json!({ "id": 1 }));
    assert!(deck["noRepair"].is_null() && deck["counts"]["errors"].as_u64().unwrap() > 0);
    let web = ask(&s, "check", json!({ "id": 2 }));
    assert!(web["noRepair"].as_str().unwrap().contains("web pages"));
    assert_eq!(ask(&s, "check", json!({ "id": 3 }))["state"], "failed");
    assert!(call(&s, "save", json!({ "id": 2 })).is_err() && call(&s, "issues", json!({ "id": 3 })).is_err() && call(&s, "check", json!({ "id": 99 })).is_err());
    let slide = ask(&s, "issues", json!({ "id": 1 }));
    assert!(slide["issues"].as_array().unwrap().iter().any(|i| i["where"] == "Slide 1"));
}

#[test]
fn the_window_cannot_name_a_path() {
    let s = Shared::default();
    for name in ["add", "report", "path", "../check", ""] {
        assert!(call(&s, name, json!({ "path": "/etc/passwd" })).is_err(), "{name}");
    }
}

fn made() -> Made {
    Made { words: "December 26, 2026, 3:30 PM".into(), iso: "2026-12-26T15:30:00-05:00".into() }
}

/// A folder with a repaired file, others, and one that cannot be read.
fn folder(t: &Path) -> (Shared, Vec<u64>) {
    put(t, "Syllabus.docx", &syllabus());
    put(t, "week 1/=SUM(A1) & \"notes\".html".replace(['"', '*'], "").as_str(), &page());
    put(t, "week 1/deck.pptx", &pptx());
    put(t, "broken.docx", b"not a zip");
    put(t, "old.pdf", b"%PDF-1.7");
    let s = Shared::default();
    let ids: Vec<u64> = s.add(&[t.to_path_buf()])["added"].as_array().unwrap().iter().map(|v| v.as_u64().unwrap()).collect();
    for id in &ids {
        ask(&s, "check", json!({ "id": id }));
        if s.list().iter().any(|f| f.id == *id && f.automatic > 0) {
            ask(&s, "save", json!({ "id": id }));
        }
    }
    (s, ids)
}

#[test]
fn the_reports_say_the_same_and_pass_their_own_rules() {
    let t = tempfile::tempdir().unwrap();
    let (s, ids) = folder(t.path());
    assert_eq!(ids.len(), 4);
    for scope in [None, Some(&ids[1..2])] {
        let html = String::from_utf8(s.report(scope, Format::Html, &made()).unwrap()).unwrap();
        let r = openstage_a11y::check_bytes("report.html", html.as_bytes(), &Default::default()).unwrap();
        let bad: Vec<String> = r.findings.iter().map(|f| format!("{} {}", f.key, f.message)).collect();
        assert!(bad.is_empty(), "the report has issues of its own: {bad:#?}");
        assert!(html.contains("December 26, 2026") && !html.contains("<outline>"));
        assert!(!html.contains("http"), "a report asks for nothing from a network");
        let pdf = s.report(scope, Format::Pdf, &made()).unwrap();
        assert!(pdf.starts_with(b"%PDF-1.7"));
    }
    let html = String::from_utf8(s.report(None, Format::Html, &made()).unwrap()).unwrap();
    for words in ["Repaired", "Syllabus - accessible.docx", "PDF files (PDF Remediator checks these): 1", "could not be checked", "Issues found in each file", "Section 508: E205.4 (WCAG 2.0, 1.1.1)"] {
        assert!(html.contains(words), "{words}");
    }
    let csv = String::from_utf8(s.report(None, Format::Csv, &made()).unwrap()).unwrap();
    assert!(csv.lines().all(|l| l.matches("\",\"").count() == 12), "every row has the same cells");
    assert!(csv.contains("Repaired in the copy") && csv.contains("Not checked"));
    let json: Value = serde_json::from_slice(&s.report(None, Format::Json, &made()).unwrap()).unwrap();
    assert_eq!(json["files"].as_array().unwrap().len(), 4);
    assert!(!json.to_string().contains(&t.path().to_string_lossy().into_owned()), "a report does not name this computer's folders");
}

#[test]
fn a_folder_scan_writes_its_reports_in_the_folder() {
    let t = tempfile::tempdir().unwrap();
    let (s, ids) = folder(t.path());
    let args = json!({ "ids": ids, "formats": ["html", "csv", "pdf", "json"], "made": { "words": "today", "iso": "2026-12-26" } });
    let first = ask(&s, "folder_reports", args.clone());
    assert_eq!(first["names"], json!(["Accessibility report.html", "Accessibility report.csv", "Accessibility report.pdf", "Accessibility report.json"]));
    assert_eq!(ask(&s, "folder_reports", args)["names"][0], "Accessibility report (2).html");
    // Neither the reports nor the copies are checked in the next scan.
    let again = Shared::default();
    assert_eq!(again.add(&[t.path().to_path_buf()])["added"].as_array().unwrap().len(), 4);
}

#[test]
fn a_folder_scan_takes_in_the_files_already_in_the_list() {
    let t = tempfile::tempdir().unwrap();
    let one = put(t.path(), "unit/Syllabus.docx", &syllabus());
    put(t.path(), "unit/deck.pptx", &pptx());
    let s = Shared::default();
    let alone = s.add(&[one.clone()])["added"][0].clone();
    let got = s.add(&[t.path().to_path_buf()]);
    assert_eq!((&got["already"], &got["listed"], got["added"].as_array().unwrap().len()), (&json!(1), &json!([alone]), 1));
    // The reports go in the folder that was chosen, also for a file that was first added by itself.
    ask(&s, "check", json!({ "id": alone }));
    let wrote = ask(&s, "folder_reports", json!({ "ids": [alone], "formats": ["csv"], "made": {} }));
    assert_eq!(wrote["names"], json!(["Accessibility report.csv"]));
    assert!(t.path().join("Accessibility reports/Accessibility report.csv").is_file());
    // Choosing the file by itself again does not take it out of its folder.
    s.add(&[one]);
    assert_eq!(s.list()[0].folder, "unit");
}

#[test]
fn two_hundred_files_go_through_by_themselves() {
    let t = tempfile::tempdir().unwrap();
    let (a, b, c) = (syllabus(), pptx(), page());
    for i in 0..200 {
        match i % 4 {
            0 => put(t.path(), &format!("{i}.pptx"), &b),
            1 => put(t.path(), &format!("{i}.html"), &c),
            _ => put(t.path(), &format!("sub/{i}.docx"), &a),
        };
    }
    let s = Shared::default();
    let ids: Vec<u64> = s.add(&[t.path().to_path_buf()])["added"].as_array().unwrap().iter().map(|v| v.as_u64().unwrap()).collect();
    for id in &ids {
        if ask(&s, "check", json!({ "id": id }))["automatic"].as_u64().unwrap() > 0 {
            ask(&s, "save", json!({ "id": id }));
        }
    }
    let done = ask(&s, "folder_reports", json!({ "ids": ids, "formats": ["html", "csv", "pdf", "json"], "made": {} }));
    assert_eq!((ids.len(), done["names"].as_array().unwrap().len(), names(&t.path().join("sub")).len()), (200, 4, 200));
}

#[test]
fn an_old_doc_is_read_through_word_and_never_changed() {
    let t = tempfile::tempdir().unwrap();
    let old = b"\xd0\xcf\x11\xe0 an old file";
    let path = put(t.path(), "Outline.doc", old);
    put(t.path(), "New inside.doc", &syllabus());
    let times = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let asked = times.clone();
    let s = Shared::with_word(Box::new(move |doc| {
        asked.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        if doc.starts_with(b"\xd0\xcf") { Ok(syllabus()) } else { Err("Word could not read it.".into()) }
    }));
    s.add(&[path.clone(), t.path().join("New inside.doc")]);
    let f = ask(&s, "check", json!({ "id": 1 }));
    assert_eq!((&f["state"], &f["old"], &f["kind"]), (&json!("checked"), &json!(true), &json!("docx")), "{f:#}");
    let issues = ask(&s, "issues", json!({ "id": 1 }));
    assert!(issues["limits"][0].as_str().unwrap().contains(".doc file"), "{issues:#}");
    let alt = find(&issues, "alt-missing");
    assert!(ask(&s, "context", json!({ "id": 1, "index": alt }))["picture"]["data"].is_string());
    ask(&s, "decide", json!({ "id": 1, "index": alt, "decision": { "is": "repair", "answer": "A map of the campus" } }));
    let saved = ask(&s, "save", json!({ "id": 1 }));
    assert_eq!(saved["copy"]["name"], "Outline - accessible.docx", "{saved:#}");
    assert_eq!(std::fs::read(&path).unwrap(), old, "the original is as it was");
    assert_eq!(names(t.path()), ["New inside.doc", "Outline - accessible.docx", "Outline.doc"], "nothing else is left behind");

    // A .docx that is only named .doc is read as it is, and Word is asked once for a file that has not changed.
    assert_eq!(ask(&s, "check", json!({ "id": 2 }))["state"], "checked");
    ask(&s, "check", json!({ "id": 1 }));
    assert_eq!(times.load(std::sync::atomic::Ordering::SeqCst), 1);
    let made = Made { words: String::new(), iso: String::new() };
    let csv = String::from_utf8(s.report(None, Format::Csv, &made).unwrap()).unwrap();
    assert!(csv.contains("Older Word file (.doc)"), "{csv}");

    // A changed original is noticed, and what Word says about it is shown.
    std::fs::write(&path, b"something else").unwrap();
    assert!(call(&s, "save", json!({ "id": 1 })).is_err());
    assert_eq!(ask(&s, "check", json!({ "id": 1 }))["problem"], "Word could not read it.");
}

/// Windows notes on a file that it came from the internet. Word is not given such a file, and a copy keeps the note.
#[cfg(windows)]
#[test]
fn a_downloaded_file_stays_marked() {
    let t = tempfile::tempdir().unwrap();
    let note = |name: &str| std::path::PathBuf::from(format!("{}:Zone.Identifier", t.path().join(name).display()));
    let s = Shared::with_word(Box::new(|_| panic!("Word is not asked")));
    s.add(&[put(t.path(), "a.doc", b"\xd0\xcf\x11\xe0"), put(t.path(), "b.docx", &syllabus())]);
    for name in ["a.doc", "b.docx"] {
        std::fs::write(note(name), "[ZoneTransfer]\r\nZoneId=3\r\nHostUrl=https://example.org/private\r\n").unwrap();
    }
    assert!(ask(&s, "check", json!({ "id": 1 }))["problem"].as_str().unwrap().contains("Unblock"));
    ask(&s, "check", json!({ "id": 2 }));
    ask(&s, "accept_all", json!({ "id": 2 }));
    ask(&s, "save", json!({ "id": 2 }));
    let kept = std::fs::read_to_string(note("b - accessible.docx")).unwrap();
    assert!(kept.contains("ZoneId=3") && !kept.contains("example.org"), "{kept}");
}

/// A page can name a picture on another computer. Asking Windows for it would sign the person in there.
#[test]
fn a_page_can_not_send_access_to_another_computer() {
    let t = tempfile::tempdir().unwrap();
    std::fs::create_dir(t.path().join("in")).unwrap();
    put(t.path(), "out.png", b"outside");
    let page = |src: &str| format!("<!doctype html><html lang=\"en\"><head><title>A page</title></head><body><h1>A page</h1><img src=\"{src}\"></body></html>");
    for (i, src) in ["..\\out.png", "%2e%2e%5Cout.png", "\\\\localhost\\x\\out.png", "../out.png"].iter().enumerate() {
        let s = Shared::default();
        s.add(&[put(&t.path().join("in"), &format!("{i}.html"), page(src).as_bytes())]);
        ask(&s, "check", json!({ "id": 1 }));
        let issues = ask(&s, "issues", json!({ "id": 1 }));
        let c = ask(&s, "context", json!({ "id": 1, "index": find(&issues, "alt-missing") }));
        assert!(c["picture"].is_object() && c["picture"]["data"].is_null(), "{src}: {c}");
    }
}

#[test]
fn an_old_doc_without_word_says_so() {
    let t = tempfile::tempdir().unwrap();
    let s = Shared::default();
    s.add(&[put(t.path(), "Outline.doc", b"\xd0\xcf\x11\xe0")]);
    let f = ask(&s, "check", json!({ "id": 1 }));
    assert_eq!(f["state"], "failed");
    assert!(f["problem"].as_str().unwrap().contains(if cfg!(windows) { "needs Microsoft Word" } else { "only on Windows" }), "{f:#}");
}

#[test]
fn a_presentation_is_repaired_as_a_word_file_is() {
    let t = tempfile::tempdir().unwrap();
    let s = Shared::default();
    let original = pptx();
    s.add(&[put(t.path(), "tides.pptx", &original)]);
    let before = ask(&s, "check", json!({ "id": 1 }));
    assert_eq!((&before["pictures"], &before["slides"]), (&json!(1), &json!(1)), "both wait for a person's words: {before:#}");
    let issues = ask(&s, "issues", json!({ "id": 1 }));
    let answer = |rule: &str, words: &str| ask(&s, "decide", json!({ "id": 1, "index": find(&issues, rule), "decision": { "is": "repair", "answer": words } }));
    answer("alt-missing", "The moon over a beach at low tide");
    let last = answer("slide-title", "Tides");
    assert_eq!((&last["file"]["pictures"], &last["file"]["slides"]), (&json!(0), &json!(0)));
    ask(&s, "accept_all", json!({ "id": 1 }));
    let saved = ask(&s, "save", json!({ "id": 1 }));
    assert_eq!(saved["copy"]["name"], "tides - accessible.pptx");
    assert_eq!(saved["copy"]["skipped"], json!([]));
    assert_eq!(saved["copy"]["counts"]["errors"], 0, "{saved:#}");
    assert_eq!(std::fs::read(t.path().join("tides.pptx")).unwrap(), original, "the original is as it was");
    let copy = ask(&s, "open_copy", json!({ "id": 1 }));
    let again = ask(&s, "check", json!({ "id": copy["id"] }));
    assert_eq!(again["counts"]["errors"], 0);
}

#[test]
fn every_suggestion_is_accepted_at_once_but_no_words_are_made_up() {
    let t = tempfile::tempdir().unwrap();
    let s = Shared::default();
    s.add(&[put(t.path(), "a.docx", &syllabus())]);
    assert!(call(&s, "accept_all", json!({ "id": 1 })).is_err(), "it has not been checked");
    let before = ask(&s, "check", json!({ "id": 1 }));
    let issues = ask(&s, "issues", json!({ "id": 1 }));
    // One heading was left as it is on purpose, and stays so.
    ask(&s, "decide", json!({ "id": 1, "index": find(&issues, "heading-unmarked"), "decision": { "is": "leave" } }));
    let got = ask(&s, "accept_all", json!({ "id": 1 }));
    assert_eq!(got["accepted"].as_u64().unwrap() + 1, before["suggested"].as_u64().unwrap(), "{before:#}");
    assert_eq!(got["file"]["suggested"], 0);
    assert_eq!(got["file"]["pictures"], 1, "and is counted, so that saving can ask for them");
    let after = ask(&s, "issues", json!({ "id": 1 }));
    let state = |rule: &str| after["issues"].as_array().unwrap().iter().filter(|i| i["rule"] == rule).map(|i| i["decision"]["is"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    assert_eq!(state("alt-missing"), ["open"], "a picture waits for a person's words");
    assert_eq!(state("heading-unmarked"), ["leave", "repair"]);
    assert_eq!(ask(&s, "accept_all", json!({ "id": 1 }))["accepted"], 0);
    assert_eq!(ask(&s, "save", json!({ "id": 1 }))["copy"]["skipped"], json!([]));
}
