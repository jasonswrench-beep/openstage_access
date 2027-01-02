// SPDX-License-Identifier: Apache-2.0
//! The files a person is working on, what was found in each, what they decided about it, and the copies made.
//!
//! The window talks to this through [`call`], which names files by number and never by path: a path comes only from the
//! person, through the computer's own file boxes or by dropping files on the window ([`Shared::add`]).

use crate::files::{self, cannot_read, find, is_old, write_new, COPY_ENDING, REPORT_FOLDER};
use crate::report::{self, Format, Made};
use crate::views::{self, FileView, Issue};
use openstage_a11y::context::context;
use openstage_a11y::repair::{offers, repair, Choice, Done, Offer, Skipped, Tier};
use openstage_a11y::{check_path, Error, Options, Report};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

/// The largest picture sent to the window, in bytes.
const LARGEST_PICTURE: usize = 24 * 1024 * 1024;

/// What a person decided about an issue in a Word or PowerPoint file.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "is", rename_all = "kebab-case")]
pub enum Decision {
    /// Nothing yet.
    #[default]
    Open,
    /// To be repaired in the next copy.
    Repair {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        answer: Option<String>,
        #[serde(default)]
        decorative: bool,
    },
    /// To be left as it is.
    Leave,
}

#[derive(Debug, Clone)]
pub struct Checked {
    pub report: Report,
    /// One for each finding of a Word or PowerPoint file, in the same order; empty for a web page.
    pub offers: Vec<Offer>,
    pub no_repair: Option<String>,
    /// What the file held when it was checked.
    pub mark: u64,
}

#[derive(Debug, Clone)]
pub enum State {
    Waiting,
    Checked(Box<Checked>),
    Failed(String),
}

/// A repaired copy that was saved.
#[derive(Debug, Clone)]
pub struct Copy {
    pub path: PathBuf,
    pub done: Vec<Done>,
    pub skipped: Vec<Skipped>,
    /// The choices it was made with.
    pub choices: Vec<Choice>,
    pub checked: Checked,
}

#[derive(Debug, Clone)]
pub struct Entry {
    pub id: u64,
    pub path: PathBuf,
    pub root: Option<PathBuf>,
    pub kind: &'static str,
    pub state: State,
    /// By the offer's id.
    pub decisions: HashMap<String, Decision>,
    pub copy: Option<Copy>,
    /// For an old .doc file, the .docx that Word made of it and the mark of the file it was made from.
    pub docx: Option<(u64, Arc<Vec<u8>>)>,
}

impl Entry {
    pub fn name(&self) -> String {
        name_of(&self.path)
    }
    pub fn is_old(&self) -> bool {
        is_old(&self.path)
    }
    /// Whether an issue still waits, with a suggestion that can be accepted as it is.
    pub fn suggested(&self, o: &Offer) -> bool {
        o.tier == Tier::Guided && !views::needs_answer(o) && self.decision(o) == Decision::Open
    }
    /// The name the engine is told: it goes by the ending.
    fn engine_name(&self) -> String {
        if self.is_old() { format!("{}x", self.name()) } else { self.name() }
    }
    /// What was decided about an offer. A repair that needs no asking is made unless the person leaves it out.
    pub fn decision(&self, o: &Offer) -> Decision {
        self.decisions.get(&o.id).cloned().unwrap_or(if o.tier == Tier::Automatic { Decision::Repair { answer: None, decorative: false } } else { Decision::Open })
    }
    pub fn chosen(&self, c: &Checked) -> Vec<Choice> {
        let choice = |o: &Offer| match self.decision(o) {
            Decision::Repair { answer, decorative } => Some(Choice { id: o.id.clone(), answer, decorative }),
            _ => None,
        };
        c.offers.iter().filter_map(choice).collect()
    }
    pub fn checked(&self) -> Option<&Checked> {
        match &self.state {
            State::Checked(c) => Some(c),
            _ => None,
        }
    }
}

#[derive(Debug, Default)]
pub struct Session {
    pub files: Vec<Entry>,
    next: u64,
    /// What was left out of the folders that were chosen, in words.
    pub left_out: BTreeMap<String, usize>,
}

/// Makes a .docx of the contents of an old .doc file, or says why it could not.
pub type Convert = Box<dyn Fn(&[u8]) -> Result<Vec<u8>, String> + Send + Sync>;

/// The session, shared by the window's calls. The slow work is done outside the lock.
#[derive(Default)]
pub struct Shared {
    session: Mutex<Session>,
    convert: Option<Convert>,
}

type Answer<T> = Result<T, String>;

#[cfg(windows)]
pub const NO_WORD: &str = "Access needs Microsoft Word on this computer to read an old .doc file. Save the file as .docx in another program, and check that instead.";
/// Only on Windows can Access ask Word for this.
#[cfg(not(windows))]
pub const NO_WORD: &str = "Access can read old .doc files only on Windows. Open this one in Word, save it as .docx, and check that instead.";
/// Word would open it hidden, without its Protected View.
const DOWNLOADED: &str = "Windows notes that this old .doc file came from the internet or by email, so Access does not have Word open it by itself. If you trust it, open it in Word, choose Enable Editing, save it as .docx, and check that instead. Or right-click the file, choose Properties, tick Unblock, and check it again.";
/// How much of what Word made is kept at once, in bytes. The rest is made again when it is needed.
const KEEP: usize = 300_000_000;

const GONE: &str = "This file is no longer in the list.";

fn name_of(path: &Path) -> String {
    path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

fn mark_of(bytes: &[u8]) -> u64 {
    let mut h = DefaultHasher::new();
    bytes.hash(&mut h);
    h.finish()
}

fn why(e: Error) -> String {
    match e {
        Error::Read(s) => format!("It could not be read: {s}."),
        Error::Unsupported(s) => format!("It cannot be checked: {s}."),
        Error::Damaged(s) => format!("It could not be checked. It may be damaged, or not the kind of file its name says ({s})."),
    }
}

/// Checks a file as it is now.
fn check(path: &Path, kind: &str, bytes: &[u8]) -> Answer<Checked> {
    if kind != "html" {
        return check_office(&name_of(path), bytes);
    }
    let report = check_path(path, &Options::default()).map_err(why)?;
    Ok(Checked { report, offers: Vec::new(), no_repair: Some("Access checks web pages but does not repair them yet. Each issue says what to do.".into()), mark: mark_of(bytes) })
}

/// Checks a Word or PowerPoint file, and finds what can be repaired in it.
fn check_office(name: &str, bytes: &[u8]) -> Answer<Checked> {
    let mark = mark_of(bytes);
    match offers(name, bytes, &Options::default()) {
        Ok(o) => Ok(Checked { report: o.report, offers: o.offers, no_repair: None, mark }),
        // A signed file, say, can be checked but not repaired.
        Err(e) => {
            let report = openstage_a11y::check_bytes(name, bytes, &Options::default()).map_err(why)?;
            let reason = match e {
                Error::Read(s) | Error::Unsupported(s) | Error::Damaged(s) => s,
            };
            Ok(Checked { report, offers: Vec::new(), no_repair: Some(format!("Access can check this file but not repair it: {reason}.")), mark })
        }
    }
}

impl Shared {
    /// A session that can also read old .doc files, through `convert`.
    pub fn with_word(convert: Convert) -> Shared {
        Shared { convert: Some(convert), ..Shared::default() }
    }

    pub fn lock(&self) -> MutexGuard<'_, Session> {
        // A call that failed half way leaves nothing half changed, so the session is still good.
        self.session.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn with<T>(&self, id: u64, f: impl FnOnce(&mut Entry) -> Answer<T>) -> Answer<T> {
        f(self.lock().files.iter_mut().find(|e| e.id == id).ok_or(GONE)?)
    }

    fn entry(&self, id: u64) -> Answer<Entry> {
        self.with(id, |e| Ok(e.clone()))
    }

    /// Adds what a person chose, files or folders. Gives the numbers of the files added, those of the files that were in
    /// the list already, and what was left out.
    pub fn add(&self, chosen: &[PathBuf]) -> Value {
        let found = find(chosen);
        let mut s = self.lock();
        let (mut ids, mut again) = (Vec::new(), Vec::new());
        for (path, root) in found.files {
            if let Some(e) = s.files.iter_mut().find(|e| e.path == path) {
                again.push(e.id);
                // It now belongs to the folder that was chosen last, where that folder's reports go.
                e.root = root.or(e.root.take());
                continue;
            }
            s.next += 1;
            let id = s.next;
            let kind = files::kind(&path).unwrap_or("html");
            s.files.push(Entry { id, path, root, kind, state: State::Waiting, decisions: HashMap::new(), copy: None, docx: None });
            ids.push(id);
        }
        for (what, n) in &found.left_out {
            *s.left_out.entry(what.clone()).or_insert(0) += n;
        }
        let left: Vec<Value> = found.left_out.iter().map(|(what, n)| json!({ "what": what, "count": n })).collect();
        json!({ "added": ids, "already": again.len(), "listed": again, "leftOut": left })
    }

    pub fn list(&self) -> Vec<FileView> {
        self.lock().files.iter().map(views::file).collect()
    }

    /// Checks a file, or checks it again. Decisions stay for the issues that are still there.
    pub fn check(&self, id: u64) -> Answer<FileView> {
        let e = self.entry(id)?;
        let done = self.check_now(&e);
        if let Ok((_, Some((_, docx)))) = &done {
            self.make_room(id, docx.len());
        }
        self.with(id, |e| {
            let done = done.map(|(new, docx)| {
                e.docx = docx;
                new
            });
            match done {
                Ok(new) => {
                    if let Some(old) = e.checked().filter(|old| old.mark != new.mark) {
                        let same = |id: &String| {
                            let of = |c: &Checked| c.offers.iter().find(|o| &o.id == id).map(|o| (o.before.clone(), o.places));
                            of(old).is_some() && of(old) == of(&new)
                        };
                        let keep: Vec<String> = e.decisions.keys().filter(|id| same(id)).cloned().collect();
                        e.decisions.retain(|id, _| keep.contains(id));
                    }
                    e.state = State::Checked(Box::new(new));
                }
                Err(why) => e.state = State::Failed(why),
            }
            Ok(views::file(e))
        })
    }

    /// Lets go of what Word made for other files, the first ones first, until `more` fits beside it.
    fn make_room(&self, id: u64, more: usize) {
        let mut session = self.lock();
        let size = |e: &Entry| e.docx.as_ref().map_or(0, |(_, d)| d.len());
        let mut kept = more + session.files.iter().filter(|e| e.id != id).map(size).sum::<usize>();
        for e in session.files.iter_mut().filter(|e| e.id != id) {
            if kept <= KEEP {
                break;
            }
            kept -= size(e);
            e.docx = None;
        }
    }

    fn as_docx(&self, doc: &[u8]) -> Answer<Vec<u8>> {
        self.convert.as_ref().ok_or(NO_WORD)?(doc)
    }

    /// Checks a file as it is now. For an old .doc file it also gives the .docx that was checked.
    #[allow(clippy::type_complexity)]
    fn check_now(&self, e: &Entry) -> Answer<(Checked, Option<(u64, Arc<Vec<u8>>)>)> {
        let bytes = std::fs::read(&e.path).map_err(|e| cannot_read(&e))?;
        if !e.is_old() {
            return Ok((check(&e.path, e.kind, &bytes)?, None));
        }
        let mark = mark_of(&bytes);
        let docx = match &e.docx {
            Some((m, docx)) if *m == mark => docx.clone(),
            // Some files named .doc are .docx files inside.
            _ if bytes.starts_with(b"PK") => Arc::new(bytes),
            _ if self.convert.is_some() && files::from_internet(&e.path) => return Err(DOWNLOADED.into()),
            _ => Arc::new(self.as_docx(&bytes)?),
        };
        let checked = Checked { mark, ..check_office(&e.engine_name(), &docx)? };
        Ok((checked, Some((mark, docx))))
    }

    pub fn issues(&self, id: u64) -> Answer<Value> {
        let e = self.entry(id)?;
        let c = e.checked().ok_or("This file has not been checked.")?;
        let issues: Vec<Issue> = (0..c.report.findings.len()).map(|i| views::issue(c, e.kind, i, c.offers.get(i).map_or(Decision::Open, |o| e.decision(o)))).collect();
        Ok(json!({ "file": views::file(&e), "issues": issues, "manual": views::manual(c), "limits": views::limits(&e, c) }))
    }

    /// What to show beside an issue. A picture comes as a `data:` address.
    pub fn context(&self, id: u64, index: usize) -> Answer<Value> {
        let e = self.entry(id)?;
        let c = e.checked().ok_or("This file has not been checked.")?;
        let bytes = self.as_checked(&e, c)?.ok_or("The file has changed since it was checked. Check it again.")?;
        let folder = e.path.parent().map(Path::to_path_buf).unwrap_or_default();
        // Only a file inside the page's own folder: a page could name one on another computer.
        let load = |name: &str| {
            let path = openstage_a11y::paths::on_disk(&folder, name)?;
            let small = std::fs::metadata(&path).map_or(false, |m| m.is_file() && m.len() <= LARGEST_PICTURE as u64);
            small.then(|| std::fs::read(&path).ok()).flatten()
        };
        let c = context(&e.engine_name(), &bytes, index, &Options::default(), &load).map_err(why)?;
        let mut v = serde_json::to_value(&c).map_err(|e| e.to_string())?;
        if let Some(p) = c.picture.filter(|p| !p.bytes.is_empty() && p.bytes.len() <= LARGEST_PICTURE) {
            v["picture"]["data"] = json!(format!("data:{};base64,{}", p.media, base64(&p.bytes)));
        }
        Ok(v)
    }

    /// Notes what a person decided about an issue. An answer that the repair would refuse is refused here, with why.
    pub fn decide(&self, id: u64, index: usize, decision: Decision) -> Answer<Value> {
        let e = self.entry(id)?;
        let c = e.checked().ok_or("This file has not been checked.")?;
        let offer = c.offers.get(index).ok_or("This issue cannot be repaired here.")?.clone();
        let decision = match decision {
            Decision::Repair { answer, decorative } => {
                if offer.tier == Tier::ByHand {
                    return Err(format!("This issue is repaired in {} itself.", if e.kind == "pptx" { "PowerPoint" } else { "Word" }));
                }
                let answer = answer.map(|a| a.trim().to_string()).filter(|a| !a.is_empty());
                if answer.is_none() && !decorative && views::needs_answer(&offer) {
                    return Err("Type an answer first.".into());
                }
                let choice = Choice { id: offer.id.clone(), answer: answer.clone(), decorative };
                let bytes = self.unchanged(&e, c)?;
                let tried = repair(&e.engine_name(), &bytes, &[choice], false, &Options::default()).map_err(why)?;
                if let Some(s) = tried.skipped.first() {
                    return Err(s.reason.clone());
                }
                Decision::Repair { answer, decorative }
            }
            other => other,
        };
        self.with(id, |e| {
            e.decisions.insert(offer.id.clone(), decision);
            Ok(())
        })?;
        self.one(id, index)
    }

    /// Accepts the suggestion of every issue of the same rule that is still open. Gives how many.
    pub fn accept_like(&self, id: u64, index: usize) -> Answer<Value> {
        let accepted = self.with(id, |e| {
            let c = e.checked().ok_or("This file has not been checked.")?;
            let rule = c.offers.get(index).ok_or("This issue cannot be repaired here.")?.rule.clone();
            let alike: Vec<String> = c.offers.iter().filter(|o| o.rule == rule && e.suggested(o)).map(|o| o.id.clone()).collect();
            for id in &alike {
                e.decisions.insert(id.clone(), Decision::Repair { answer: None, decorative: false });
            }
            Ok(alike.len())
        })?;
        let mut v = self.one(id, index)?;
        v["accepted"] = json!(accepted);
        Ok(v)
    }

    /// Accepts every suggestion in a file that is still open. What needs a person's own words goes on waiting.
    pub fn accept_all(&self, id: u64) -> Answer<Value> {
        self.with(id, |e| {
            let c = e.checked().ok_or("This file has not been checked.")?;
            let all: Vec<String> = c.offers.iter().filter(|o| e.suggested(o)).map(|o| o.id.clone()).collect();
            let accepted = all.len();
            e.decisions.extend(all.into_iter().map(|id| (id, Decision::Repair { answer: None, decorative: false })));
            Ok(json!({ "file": views::file(e), "accepted": accepted }))
        })
    }

    fn one(&self, id: u64, index: usize) -> Answer<Value> {
        let e = self.entry(id)?;
        let c = e.checked().ok_or("This file has not been checked.")?;
        let issue = views::issue(c, e.kind, index, c.offers.get(index).map_or(Decision::Open, |o| e.decision(o)));
        Ok(json!({ "file": views::file(&e), "issue": issue }))
    }

    /// What was checked, or nothing when the file has changed since: every choice is a place in it.
    fn as_checked(&self, e: &Entry, c: &Checked) -> Answer<Option<Arc<Vec<u8>>>> {
        let bytes = std::fs::read(&e.path).map_err(|e| cannot_read(&e))?;
        if mark_of(&bytes) != c.mark {
            return Ok(None);
        }
        Ok(Some(match &e.docx {
            Some((_, docx)) => docx.clone(),
            // It was let go to save memory, so Word makes it again.
            None if e.is_old() && !bytes.starts_with(b"PK") => Arc::new(self.as_docx(&bytes)?),
            None => Arc::new(bytes),
        }))
    }

    fn unchanged(&self, e: &Entry, c: &Checked) -> Answer<Arc<Vec<u8>>> {
        self.as_checked(e, c)?.ok_or_else(|| "The file has changed since it was checked, so nothing was repaired. Check it again.".into())
    }

    /// Saves a repaired copy beside the original, or in `folder`, with every repair chosen. The original is only read.
    pub fn save(&self, id: u64, folder: Option<&Path>) -> Answer<FileView> {
        let e = self.entry(id)?;
        let c = e.checked().ok_or("This file has not been checked.")?;
        if let Some(why) = &c.no_repair {
            return Err(why.clone());
        }
        let choices = e.chosen(c);
        if choices.is_empty() {
            return Err("No repair has been chosen, so there is nothing to save.".into());
        }
        let bytes = self.unchanged(&e, c)?;
        let made = repair(&e.engine_name(), &bytes, &choices, false, &Options::default()).map_err(why)?;
        if made.done.is_empty() {
            let reason = made.skipped.first().map(|s| s.reason.clone()).unwrap_or_default();
            return Err(format!("None of the repairs could be made, so nothing was saved. {reason}"));
        }
        let extension = e.path.extension().filter(|_| !e.is_old()).map(|x| x.to_string_lossy().into_owned()).unwrap_or_else(|| "docx".into());
        let path = write_new(&e.path, folder, COPY_ENDING, &extension, &made.bytes)?;
        if files::from_internet(&e.path) {
            files::mark_from_internet(&path);
        }
        let checked = check_office(&name_of(&path), &made.bytes)?;
        self.with(id, |e| {
            e.copy = Some(Copy { path, done: made.done, skipped: made.skipped, choices, checked });
            Ok(views::file(e))
        })
    }

    /// Adds the repaired copy to the list, to go on with it. Gives its number.
    pub fn open_copy(&self, id: u64) -> Answer<Value> {
        let e = self.entry(id)?;
        let copy = e.copy.ok_or("This file has no repaired copy.")?;
        let added = self.add(std::slice::from_ref(&copy.path));
        let s = self.lock();
        let new = s.files.iter().find(|f| f.path == copy.path).map(|f| f.id).ok_or("The repaired copy is no longer there.")?;
        Ok(json!({ "id": new, "added": added["added"] }))
    }

    /// The path of a file or of its copy, for the computer to open. It is never given to the window.
    pub fn path(&self, id: u64, copy: bool) -> Answer<PathBuf> {
        let e = self.entry(id)?;
        if copy {
            e.copy.map(|c| c.path).ok_or_else(|| "This file has no repaired copy.".into())
        } else {
            Ok(e.path)
        }
    }

    /// Whether a path is one of the files in the list or a repaired copy, so that nothing is saved over it.
    pub fn is_open(&self, path: &Path) -> bool {
        let real = |p: &Path| p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
        let path = real(path);
        self.lock().files.iter().any(|e| real(&e.path) == path || e.copy.as_ref().is_some_and(|c| real(&c.path) == path))
    }

    pub fn remove(&self, id: u64) {
        let mut s = self.lock();
        s.files.retain(|e| e.id != id);
        if s.files.is_empty() {
            s.left_out.clear();
        }
    }

    pub fn clear(&self) {
        let mut s = self.lock();
        s.files.clear();
        s.left_out.clear();
    }

    /// A report on the files numbered, or on all.
    pub fn report(&self, ids: Option<&[u64]>, format: Format, made: &Made) -> Answer<Vec<u8>> {
        let (files, left): (Vec<Entry>, Vec<(String, usize)>) = {
            let s = self.lock();
            let files = s.files.iter().filter(|e| ids.map_or(true, |i| i.contains(&e.id)) && !matches!(e.state, State::Waiting)).cloned().collect();
            (files, if ids.is_some_and(|i| i.len() == 1) { Vec::new() } else { s.left_out.clone().into_iter().collect() })
        };
        if files.is_empty() {
            return Err("There is nothing to report yet: no file has been checked.".into());
        }
        report::write(&files, &left, format, made)
    }

    /// Writes a folder scan's reports in a folder of their own inside the folder that was scanned.
    pub fn folder_reports(&self, ids: &[u64], formats: &[Format], made: &Made) -> Answer<Value> {
        let root = self.lock().files.iter().find(|e| ids.contains(&e.id)).and_then(|e| e.root.clone()).ok_or("These files did not come from a folder.")?;
        let folder = root.join(REPORT_FOLDER);
        std::fs::create_dir_all(&folder).map_err(|e| format!("The reports could not be saved in {}: {e}.", root.display()))?;
        let mut names = Vec::new();
        for f in formats {
            let bytes = self.report(Some(ids), *f, made)?;
            names.push(name_of(&write_new(Path::new("Accessibility report"), Some(&folder), "", f.extension(), &bytes)?));
        }
        Ok(json!({ "folder": REPORT_FOLDER, "names": names }))
    }

    /// The name a report's file box starts with.
    pub fn report_name(&self, ids: Option<&[u64]>, format: Format) -> String {
        let s = self.lock();
        let one = match ids {
            Some([id]) => s.files.iter().find(|e| e.id == *id).map(|e| e.path.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()),
            _ => None,
        };
        let stem = one.map_or_else(|| "Accessibility report".to_string(), |n| format!("{n} - accessibility report"));
        format!("{stem}.{}", format.extension())
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", default)]
#[derive(Default)]
struct Args {
    id: u64,
    index: usize,
    decision: Decision,
    ids: Vec<u64>,
    formats: Vec<Format>,
    made: Made,
}

/// One call from the window. None of them takes a path, opens a file box or a program: the window's own shell does that.
pub fn call(s: &Shared, name: &str, args: Value) -> Answer<Value> {
    let a: Args = serde_json::from_value(if args.is_null() { json!({}) } else { args }).map_err(|e| format!("The window asked for something it should not: {e}"))?;
    let v = |x: FileView| serde_json::to_value(x).map_err(|e| e.to_string());
    match name {
        "list" => serde_json::to_value(s.list()).map_err(|e| e.to_string()),
        "check" => v(s.check(a.id)?),
        "issues" => s.issues(a.id),
        "context" => s.context(a.id, a.index),
        "decide" => s.decide(a.id, a.index, a.decision),
        "accept_like" => s.accept_like(a.id, a.index),
        "accept_all" => s.accept_all(a.id),
        "save" => v(s.save(a.id, None)?),
        "open_copy" => s.open_copy(a.id),
        "remove" => {
            s.remove(a.id);
            Ok(Value::Null)
        }
        "clear" => {
            s.clear();
            Ok(Value::Null)
        }
        "folder_reports" => s.folder_reports(&a.ids, &a.formats, &a.made),
        _ => Err(format!("There is no \"{name}\" to call.")),
    }
}

fn base64(bytes: &[u8]) -> String {
    const SET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for c in bytes.chunks(3) {
        let n = u32::from(c[0]) << 16 | u32::from(*c.get(1).unwrap_or(&0)) << 8 | u32::from(*c.get(2).unwrap_or(&0));
        for i in 0..4 {
            out.push(if i <= c.len() { SET[(n >> (18 - 6 * i)) as usize & 63] as char } else { '=' });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn base64_as_everyone_writes_it() {
        assert_eq!(["", "f", "fo", "foo", "foob"].map(|s| super::base64(s.as_bytes())), ["", "Zg==", "Zm8=", "Zm9v", "Zm9vYg=="]);
    }
}
