// SPDX-License-Identifier: Apache-2.0
//! What the window and the reports are told about a file and its issues: plain values, in words.

use crate::session::{Checked, Decision, Entry, State};
use openstage_a11y::catalogue::catalogue;
use openstage_a11y::repair::{Ask, Offer, Tier};
use openstage_a11y::{Finding, Status, Where};
use serde::Serialize;

/// How serious an issue is. An error fails a rule. A warning needs a person to look, because the check cannot be sure
/// or the rule is good practice. A manual check is something no program can judge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Severity {
    Error,
    Warning,
    Manual,
}

impl Severity {
    pub fn of(f: &Finding) -> Severity {
        if f.status == Status::Fail {
            Severity::Error
        } else {
            Severity::Warning
        }
    }
    pub fn word(self) -> &'static str {
        match self {
            Severity::Error => "Error",
            Severity::Warning => "Warning",
            Severity::Manual => "Manual check",
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Counts {
    pub errors: usize,
    pub warnings: usize,
    pub manual: usize,
}

impl Counts {
    pub fn of(c: &Checked) -> Counts {
        let errors = c.report.findings.iter().filter(|f| Severity::of(f) == Severity::Error).count();
        Counts { errors, warnings: c.report.findings.len() - errors, manual: c.report.checklist.len() }
    }
    pub fn add(&mut self, o: Counts) {
        self.errors += o.errors;
        self.warnings += o.warnings;
        self.manual += o.manual;
    }
}

/// A WCAG success criterion, with its name and level.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Criterion {
    pub number: String,
    pub name: String,
    pub level: String,
}

pub fn criteria(numbers: &[String]) -> Vec<Criterion> {
    let known = &catalogue().criteria;
    numbers.iter().map(|n| Criterion { number: n.clone(), name: known.get(n).map(|c| c.name.clone()).unwrap_or_default(), level: known.get(n).map(|c| c.level.clone()).unwrap_or_default() }).collect()
}

impl Criterion {
    pub fn words(&self) -> String {
        format!("{} {} (Level {})", self.number, self.name, self.level).replace("  ", " ")
    }
}

/// The Revised Section 508 Standards take in WCAG 2.0, Level A and AA, for documents and web pages (E205.4). Criteria
/// that came with WCAG 2.1 are not in them, and neither is a rule that is good practice only.
pub fn section_508(rule: &str, numbers: &[String]) -> Option<String> {
    const NEW_IN_2_1: &[&str] = &["1.3.4", "1.3.5", "1.3.6", "1.4.10", "1.4.11", "1.4.12", "1.4.13", "2.1.4", "2.2.6", "2.3.3", "2.5.1", "2.5.2", "2.5.3", "2.5.4", "2.5.5", "2.5.6", "4.1.3"];
    let practice = openstage_a11y::catalogue::rule(rule).map_or(true, |r| r.basis != "requirement");
    let old: Vec<&str> = numbers.iter().map(String::as_str).filter(|n| !NEW_IN_2_1.contains(n)).collect();
    (!practice && !old.is_empty()).then(|| format!("E205.4 (WCAG 2.0, {})", old.join(" and ")))
}

/// Where something is, in words.
pub fn place(at: &Where, kind: &str) -> String {
    if let Some(s) = at.slide {
        return format!("Slide {s}");
    }
    let object = at.object.as_deref().unwrap_or("");
    if kind == "docx" {
        for (what, word) in [("paragraph ", "Paragraph "), ("table ", "Table "), ("link ", "Link "), ("control ", "Form field ")] {
            if let Some(n) = object.strip_prefix(what).filter(|n| n.chars().all(|c| c.is_ascii_digit())) {
                return format!("{word}{n}");
            }
        }
        if !object.is_empty() {
            return object.to_string();
        }
        return if at.id.is_some() { "An object in the text".into() } else { "The whole document".into() };
    }
    match at.line {
        Some(l) if kind == "html" => format!("Line {l}"),
        _ if kind == "pptx" => "The whole presentation".into(),
        _ => "The whole page".into(),
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Issue {
    /// The finding's place in the file's report.
    pub index: usize,
    pub rule: String,
    pub title: String,
    pub severity: Severity,
    pub message: String,
    pub fix: String,
    pub wcag: Vec<Criterion>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub section508: Option<String>,
    #[serde(rename = "where")]
    pub place: String,
    /// A few of the words it is about, to tell it from others like it.
    pub words: String,
    /// How many places have it.
    pub count: u32,
    /// What Access can do about it, in a Word or PowerPoint file.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub offer: Option<Offer>,
    pub decision: Decision,
}

pub fn title(rule: &str) -> String {
    openstage_a11y::catalogue::rule(rule).map_or_else(|| rule.to_string(), |r| r.title.clone())
}

pub fn issue(c: &Checked, kind: &str, index: usize, decision: Decision) -> Issue {
    let f = &c.report.findings[index];
    let offer = c.offers.get(index).cloned();
    let words = offer.as_ref().map(|o| o.before.clone()).filter(|b| !b.is_empty()).or_else(|| f.params.get("text").cloned()).unwrap_or_default();
    Issue {
        index,
        rule: f.rule.clone(),
        title: title(&f.rule),
        severity: Severity::of(f),
        message: f.message.clone(),
        fix: f.fix.clone(),
        wcag: criteria(&f.wcag),
        section508: section_508(&f.rule, &f.wcag),
        place: place(&f.at, kind),
        words,
        count: f.count.max(offer.as_ref().map_or(1, |o| o.places as u32)),
        offer,
        decision,
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Manual {
    pub rule: String,
    pub title: String,
    pub message: String,
    pub wcag: Vec<Criterion>,
}

pub fn manual(c: &Checked) -> Vec<Manual> {
    c.report.checklist.iter().map(|m| Manual { rule: m.rule.clone(), title: m.title.clone(), message: m.message.clone(), wcag: criteria(&m.wcag) }).collect()
}

/// The repaired copy of a file.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Copy {
    pub name: String,
    pub done: usize,
    /// Repairs that were chosen and could not be made, with why.
    pub skipped: Vec<SkippedView>,
    pub counts: Counts,
}

#[derive(Debug, Clone, Serialize)]
pub struct SkippedView {
    pub title: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileView {
    pub id: u64,
    pub name: String,
    /// The folder it is in, from the folder that was chosen; empty when it was chosen by itself.
    pub folder: String,
    pub kind: String,
    /// An old .doc file: what was checked is the .docx that Word made of it.
    pub old: bool,
    /// `waiting`, `checked` or `failed`.
    pub state: &'static str,
    /// Why it could not be checked.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub problem: Option<String>,
    pub counts: Counts,
    /// Why no repaired copy can be made of it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub no_repair: Option<String>,
    /// How many repairs the next copy would hold, how many still wait for an answer, and how many a person does in Word or
    /// PowerPoint.
    pub chosen: usize,
    pub open: usize,
    /// How many of those have a suggestion that can be accepted as it is.
    pub suggested: usize,
    /// How many pictures, tables and slides wait for a description, a caption or a title that only the person can write.
    pub pictures: usize,
    pub tables: usize,
    pub slides: usize,
    pub by_hand: usize,
    /// How many of the chosen need no asking.
    pub automatic: usize,
    /// The chosen repairs are all in the copy that was saved last.
    pub up_to_date: bool,
    /// The person gave answers that no saved copy holds.
    pub unsaved: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub copy: Option<Copy>,
}

/// The name of a file's folder below the chosen one.
pub fn folder(e: &Entry) -> String {
    let Some(root) = &e.root else { return String::new() };
    let inside = e.path.parent().and_then(|p| p.strip_prefix(root).ok()).map(|p| p.to_string_lossy().replace('\\', "/")).unwrap_or_default();
    inside
}

pub fn file(e: &Entry) -> FileView {
    let mut v = FileView {
        id: e.id,
        name: e.name(),
        folder: folder(e),
        kind: e.kind.into(),
        old: e.is_old(),
        state: "waiting",
        problem: None,
        counts: Counts::default(),
        no_repair: None,
        chosen: 0,
        open: 0,
        suggested: 0,
        pictures: 0,
        tables: 0,
        slides: 0,
        by_hand: 0,
        automatic: 0,
        up_to_date: false,
        unsaved: false,
        copy: e.copy.as_ref().map(|c| Copy {
            name: c.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
            done: c.done.len(),
            skipped: c.skipped.iter().map(|s| SkippedView { title: title(s.id.split(' ').next().unwrap_or("")), reason: s.reason.clone() }).collect(),
            counts: Counts::of(&c.checked),
        }),
    };
    match &e.state {
        State::Waiting => {}
        State::Failed(why) => {
            v.state = "failed";
            v.problem = Some(why.clone());
        }
        State::Checked(c) => {
            v.state = "checked";
            v.counts = Counts::of(c);
            v.no_repair = c.no_repair.clone();
            for o in &c.offers {
                match e.decision(o) {
                    Decision::Repair { .. } => {
                        v.chosen += 1;
                        v.automatic += usize::from(o.tier == Tier::Automatic);
                    }
                    Decision::Open if o.tier == Tier::ByHand => v.by_hand += 1,
                    Decision::Open => {
                        v.open += 1;
                        v.suggested += usize::from(e.suggested(o));
                        v.pictures += usize::from(o.ask == Ask::Description);
                        v.tables += usize::from(o.rule == "table-caption" && needs_answer(o));
                        v.slides += usize::from(o.rule == "slide-title" && needs_answer(o));
                    }
                    Decision::Leave => {}
                }
            }
            v.up_to_date = e.copy.as_ref().is_some_and(|copy| copy.choices == e.chosen(c));
            v.unsaved = !v.up_to_date && e.decisions.values().any(|d| matches!(d, Decision::Repair { .. }));
        }
    }
    v
}

/// What an answer is, for the window's fields.
pub fn needs_answer(o: &Offer) -> bool {
    o.ask != Ask::Nothing && o.suggestion.is_none()
}

const OLD: &str = "This is an older .doc file. What was checked is the .docx that Word makes of it, which can differ a little from the original.";

/// What was not checked, or not as it stands.
pub fn limits(e: &Entry, c: &Checked) -> Vec<String> {
    let old = e.is_old().then(|| OLD.to_string());
    old.into_iter().chain(c.report.limits.iter().cloned()).collect()
}
