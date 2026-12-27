// SPDX-License-Identifier: Apache-2.0
//! Reports on one file or many, as a web page, a PDF, a spreadsheet (CSV) and JSON.
//!
//! The page and the PDF say the same things in the same order. Both are held to the rules they report on: the tests
//! check the page with the engine, and the suite's PDF writer makes tagged PDF/UA-1 files.

use crate::session::{Checked, Decision, Entry, State};
use crate::views::{self, Counts, Issue, Severity};
use crate::VERSION;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    Html,
    Pdf,
    Csv,
    Json,
}

impl Format {
    pub fn extension(self) -> &'static str {
        match self {
            Format::Html => "html",
            Format::Pdf => "pdf",
            Format::Csv => "csv",
            Format::Json => "json",
        }
    }
}

/// When the report was made: in words, for people, and as `2026-12-26T15:30:00-05:00`. The window knows the local time.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Made {
    pub words: String,
    pub iso: String,
}

const NOTE: &str = "These are OpenStage Access's own counts, one for each issue it found. Other checkers count and score in their own ways, so their numbers will differ. A program can't find every barrier: the manual checks need a person.";
const LEVELS: &str = "An error fails a rule. A warning needs a person to look, because the check can't be sure or the rule is good practice. A manual check is something no program can judge.";

/// One file, ready to be written out.
struct Part {
    name: String,
    kind: &'static str,
    /// An old .doc file, checked as the .docx that Word made of it.
    old: bool,
    /// Why it could not be checked.
    problem: Option<String>,
    counts: Counts,
    copy: Option<CopyPart>,
    /// The issues of the repaired copy when there is one, else of the file.
    issues: Vec<Issue>,
    manual: Vec<views::Manual>,
    limits: Vec<String>,
}

impl Part {
    fn kind_words(&self) -> &'static str {
        if self.old { "Older Word file (.doc)" } else { kind_words(self.kind) }
    }
}

struct CopyPart {
    name: String,
    fixed: Vec<Issue>,
    skipped: Vec<(String, String)>,
    left: Counts,
}

fn kind_words(kind: &str) -> &'static str {
    match kind {
        "docx" => "Word file",
        "pptx" => "PowerPoint file",
        _ => "Web page",
    }
}

fn issues(c: &Checked, kind: &str) -> Vec<Issue> {
    let mut list: Vec<Issue> = (0..c.report.findings.len()).map(|i| views::issue(c, kind, i, Decision::Open)).collect();
    list.sort_by_key(|i| i.severity);
    list
}

fn part(e: &Entry) -> Part {
    let folder = views::folder(e);
    let name = if folder.is_empty() { e.name() } else { format!("{folder}/{}", e.name()) };
    let mut p = Part { name, kind: e.kind, old: e.is_old(), problem: None, counts: Counts::default(), copy: None, issues: Vec::new(), manual: Vec::new(), limits: Vec::new() };
    let c = match &e.state {
        State::Checked(c) => c,
        State::Failed(why) => {
            p.problem = Some(why.clone());
            return p;
        }
        State::Waiting => return p,
    };
    p.counts = Counts::of(c);
    let mut shown: &Checked = c;
    if let Some(copy) = &e.copy {
        let fixed = copy.done.iter().filter_map(|d| c.offers.iter().position(|o| o.id == d.id)).map(|i| views::issue(c, e.kind, i, Decision::Open)).collect();
        p.copy = Some(CopyPart {
            name: copy.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
            fixed,
            skipped: copy.skipped.iter().map(|s| (views::title(s.id.split(' ').next().unwrap_or("")), s.reason.clone())).collect(),
            left: Counts::of(&copy.checked),
        });
        shown = &copy.checked;
    }
    p.issues = issues(shown, e.kind);
    p.manual = views::manual(shown);
    p.limits = views::limits(e, shown);
    p
}

pub fn write(files: &[Entry], left_out: &[(String, usize)], format: Format, made: &Made) -> Result<Vec<u8>, String> {
    let parts: Vec<Part> = files.iter().map(part).collect();
    match format {
        Format::Json => serde_json::to_vec_pretty(&as_json(files, &parts, left_out, made)).map_err(|e| e.to_string()),
        Format::Csv => Ok(csv(&parts).into_bytes()),
        Format::Html => Ok(html(&document(&parts, left_out, made), made).into_bytes()),
        Format::Pdf => pdf(&document(&parts, left_out, made)),
    }
}

fn n(count: usize, one: &str, many: &str) -> String {
    if count == 1 {
        format!("1 {one}")
    } else {
        format!("{count} {many}")
    }
}

pub fn count_words(c: Counts) -> String {
    format!("{}, {}, {}", n(c.errors, "error", "errors"), n(c.warnings, "warning", "warnings"), n(c.manual, "manual check", "manual checks"))
}

// ---- the page and the PDF: one list of blocks ----

type Words = Vec<(String, bool)>;

enum Block {
    /// A heading, with a name to link to.
    Heading(u8, String, Option<String>),
    Para(Words),
    List(Vec<Words>),
    /// Its caption, and its rows; the first is the header row, and the first cell of each row can go to a heading.
    Table(String, Vec<Vec<String>>, Vec<Option<String>>),
}

struct Doc {
    title: String,
    blocks: Vec<Block>,
}

fn plain(s: impl Into<String>) -> Words {
    vec![(s.into(), false)]
}

fn labelled(label: &str, s: impl Into<String>) -> Words {
    vec![(format!("{label} "), true), (s.into(), false)]
}

fn document(parts: &[Part], left_out: &[(String, usize)], made: &Made) -> Doc {
    let one = parts.len() == 1 && left_out.is_empty();
    let title = if one { format!("Accessibility report: {}", parts[0].name) } else { "Accessibility report".to_string() };
    let mut b = Vec::new();
    let version = format!("OpenStage Access {VERSION}, using the suite's rules (A11Y-1 revision {}), which follow WCAG {} Level AA.", openstage_a11y::catalogue::catalogue().revision, openstage_a11y::catalogue::catalogue().wcag);
    b.push(Block::Para(plain(if made.words.is_empty() { format!("Made with {version}") } else { format!("Made on {} with {version}", made.words) })));
    b.push(Block::Para(plain(LEVELS)));
    b.push(Block::Para(plain(NOTE)));
    if !one {
        summary(parts, left_out, &mut b);
    }
    for (i, p) in parts.iter().enumerate() {
        file_part(p, (!one).then(|| format!("file-{}", i + 1)), if one { 2 } else { 3 }, &mut b);
    }
    Doc { title, blocks: b }
}

fn summary(parts: &[Part], left_out: &[(String, usize)], b: &mut Vec<Block>) {
    b.push(Block::Heading(2, "Summary".into(), Some("summary".into())));
    let mut total = Counts::default();
    let mut now = Counts::default();
    let (mut fixed, mut copies) = (0, 0);
    for p in parts {
        total.add(p.counts);
        now.add(p.copy.as_ref().map_or(p.counts, |c| c.left));
        if let Some(c) = &p.copy {
            fixed += c.fixed.len();
            copies += 1;
        }
    }
    let failed = parts.iter().filter(|p| p.problem.is_some()).count();
    let checked = parts.len() - failed;
    b.push(Block::Para(plain(format!("{} checked: {}.", n(checked, "file", "files"), count_words(total)))));
    if copies > 0 {
        b.push(Block::Para(plain(format!("{} made in {}. Still to do, counting each repaired copy in place of its original: {}.", n(fixed, "repair", "repairs"), n(copies, "copy", "copies"), count_words(now)))));
    }
    if failed > 0 {
        b.push(Block::Para(plain(format!("{} could not be checked. The reason is given with each one.", n(failed, "file", "files")))));
    }
    if !left_out.is_empty() {
        b.push(Block::Para(plain("Left out of the check:")));
        b.push(Block::List(left_out.iter().map(|(what, count)| plain(format!("{what}: {count}"))).collect()));
    }
    let head = ["File", "Kind", "Errors", "Warnings", "Manual checks", "Repairs made"].map(str::to_string).to_vec();
    let mut rows = vec![head];
    let mut links = vec![None];
    for (i, p) in parts.iter().enumerate() {
        let num = |c: usize| if p.problem.is_some() { "Not checked".to_string() } else { c.to_string() };
        rows.push(vec![p.name.clone(), p.kind_words().into(), num(p.counts.errors), num(p.counts.warnings), num(p.counts.manual), p.copy.as_ref().map_or(0, |c| c.fixed.len()).to_string()]);
        links.push(Some(format!("file-{}", i + 1)));
    }
    b.push(Block::Table("Issues found in each file, before any repair".into(), rows, links));

    // What to look at first: the issues found in the most files.
    let mut kinds: Vec<(String, Severity, usize, usize)> = Vec::new();
    for p in parts {
        let mut here: Vec<&str> = Vec::new();
        for i in &p.issues {
            let first = !here.contains(&i.rule.as_str());
            here.push(&i.rule);
            match kinds.iter_mut().find(|k| k.0 == i.title && k.1 == i.severity) {
                Some(k) => {
                    k.2 += 1;
                    k.3 += usize::from(first);
                }
                None => kinds.push((i.title.clone(), i.severity, 1, 1)),
            }
        }
    }
    kinds.sort_by(|a, b| (a.1, b.3, b.2, &a.0).cmp(&(b.1, a.3, a.2, &b.0)));
    if !kinds.is_empty() {
        let mut rows = vec![["Issue", "Severity", "Times found", "Files"].map(str::to_string).to_vec()];
        rows.extend(kinds.iter().map(|k| vec![k.0.clone(), k.1.word().into(), k.2.to_string(), k.3.to_string()]));
        let links = rows.iter().map(|_| None).collect();
        b.push(Block::Table("Issues still to do, by kind".into(), rows, links));
    }
    b.push(Block::Heading(2, "Each file".into(), None));
}

fn file_part(p: &Part, id: Option<String>, level: u8, b: &mut Vec<Block>) {
    let sub = if id.is_some() {
        b.push(Block::Heading(level, p.name.clone(), id));
        level + 1
    } else {
        b.push(Block::Heading(level, "Result".into(), None));
        level
    };
    if let Some(why) = &p.problem {
        b.push(Block::Para(plain(format!("{}, not checked. {why}", p.kind_words()))));
        return;
    }
    b.push(Block::Para(plain(format!("{}: {}.", p.kind_words(), count_words(p.counts)))));
    if let Some(c) = &p.copy {
        b.push(Block::Para(plain(format!("A repaired copy was saved as {}. The original was not changed. Still to do in the copy: {}.", c.name, count_words(c.left)))));
        if !c.fixed.is_empty() {
            b.push(Block::Heading(sub, "Repaired".into(), None));
            b.push(Block::List(
                c.fixed
                    .iter()
                    .map(|i| {
                        let words = if i.words.is_empty() { String::new() } else { format!(" (\u{201C}{}\u{201D})", i.words) };
                        labelled(&format!("{}:", i.title), format!("{}{words}. {}", i.place, i.offer.as_ref().map_or("", |o| o.action.as_str())))
                    })
                    .collect(),
            ));
        }
        if !c.skipped.is_empty() {
            b.push(Block::Heading(sub, "Repairs that could not be made".into(), None));
            b.push(Block::List(c.skipped.iter().map(|(t, r)| labelled(&format!("{t}:"), r.clone())).collect()));
        }
    }
    for (severity, title) in [(Severity::Error, "Errors"), (Severity::Warning, "Warnings")] {
        let mine: Vec<&Issue> = p.issues.iter().filter(|i| i.severity == severity).collect();
        if mine.is_empty() {
            continue;
        }
        b.push(Block::Heading(sub, title.into(), None));
        for i in mine {
            b.push(Block::Heading(sub + 1, i.title.clone(), None));
            b.push(Block::Para(plain(i.message.clone())));
            let mut facts = Vec::new();
            let times = if i.count > 1 { format!(", and {} more like it", i.count - 1) } else { String::new() };
            facts.push(labelled("Where:", format!("{}{times}", i.place)));
            facts.push(labelled("What to do:", i.fix.clone()));
            facts.push(labelled("Rule:", rule_words(i)));
            b.push(Block::List(facts));
        }
    }
    if p.issues.is_empty() {
        b.push(Block::Para(plain("No errors or warnings were found.")));
    }
    if !p.manual.is_empty() {
        b.push(Block::Heading(sub, "Manual checks".into(), None));
        b.push(Block::List(p.manual.iter().map(|m| labelled(&format!("{}:", m.title), m.message.clone())).collect()));
    }
    if !p.limits.is_empty() {
        b.push(Block::Heading(sub, "What was not checked".into(), None));
        b.push(Block::List(p.limits.iter().map(|l| plain(l.clone())).collect()));
    }
}

fn rule_words(i: &Issue) -> String {
    let mut w = i.rule.clone();
    if i.wcag.is_empty() {
        w.push_str(". Good practice; no WCAG criterion asks for it.");
    } else {
        w.push_str(&format!(". WCAG {}", i.wcag.iter().map(views::Criterion::words).collect::<Vec<_>>().join("; ")));
        if let Some(s) = &i.section508 {
            w.push_str(&format!(". Section 508: {s}"));
        }
        w.push('.');
    }
    w
}

fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            c if c.is_control() => out.push(' '),
            c => out.push(c),
        }
    }
    out
}

const STYLE: &str = "body{margin:0;background:#eef1f5;color:#192a43;font:16px/1.55 \"Segoe UI\",system-ui,sans-serif}\
main{max-width:60rem;margin:0 auto;padding:1.5rem 2rem 3rem;background:#fff}\
h1{font-size:1.75rem;line-height:1.25;border-bottom:4px solid #1b7a2c;padding-bottom:.75rem}h2{font-size:1.4rem;margin-top:2rem}h3{font-size:1.2rem;margin-top:1.75rem}\
h4{font-size:1.05rem;margin-bottom:.25rem}h5,h6{font-size:1rem;margin-bottom:.25rem}h1,h2,h3,h4,h5,h6,p,li,td,th{overflow-wrap:anywhere}\
p{margin:.5rem 0}a{color:#14602a}.scroll{overflow-x:auto}table{border-collapse:collapse;width:100%;margin:1rem 0}\
caption{text-align:left;font-weight:600;padding:.25rem 0}th,td{border:1px solid #7a8699;padding:.35rem .6rem;text-align:left;vertical-align:top}thead th{background:#e6f5e8}\
.skip{position:absolute;left:-999px}.skip:focus{left:1rem;top:1rem;background:#fff;padding:.5rem}a:focus-visible,.scroll:focus-visible{outline:3px solid #0b3fb3;outline-offset:2px}\
@media print{body,main{background:#fff}main{max-width:none;padding:0}}";

fn html(d: &Doc, made: &Made) -> String {
    let mut o = format!(
        "<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<meta name=\"generator\" content=\"OpenStage Access {VERSION}\">\n<meta name=\"date\" content=\"{}\">\n<title>{}</title>\n<style>{STYLE}</style>\n</head>\n<body>\n<a class=\"skip\" href=\"#main\">Skip to the report</a>\n<main id=\"main\" tabindex=\"-1\">\n<h1>{}</h1>\n",
        esc(&made.iso),
        esc(&d.title),
        esc(&d.title)
    );
    let words = |w: &Words| w.iter().map(|(t, bold)| if *bold { format!("<strong>{}</strong>", esc(t)) } else { esc(t) }).collect::<String>();
    let mut tables = 0;
    for b in &d.blocks {
        match b {
            Block::Heading(l, t, id) => {
                let id = id.as_ref().map(|i| format!(" id=\"{i}\"")).unwrap_or_default();
                o.push_str(&format!("<h{l}{id}>{}</h{l}>\n", esc(t)));
            }
            Block::Para(w) => o.push_str(&format!("<p>{}</p>\n", words(w))),
            Block::List(items) => {
                o.push_str("<ul>\n");
                items.iter().for_each(|w| o.push_str(&format!("<li>{}</li>\n", words(w))));
                o.push_str("</ul>\n");
            }
            Block::Table(caption, rows, links) => {
                tables += 1;
                // A wide table scrolls by itself, by keyboard too.
                o.push_str(&format!("<div class=\"scroll\" role=\"region\" tabindex=\"0\" aria-labelledby=\"table-{tables}\">\n<table>\n<caption id=\"table-{tables}\">{}</caption>\n", esc(caption)));
                for (i, r) in rows.iter().enumerate() {
                    o.push_str(["<thead><tr>", "<tbody>\n<tr>", "<tr>"][i.min(2)]);
                    for (k, cell) in r.iter().enumerate() {
                        let text = match (k, &links[i]) {
                            (0, Some(l)) => format!("<a href=\"#{l}\">{}</a>", esc(cell)),
                            _ => esc(cell),
                        };
                        o.push_str(&match (i, k) {
                            (0, _) => format!("<th scope=\"col\">{text}</th>"),
                            (_, 0) => format!("<th scope=\"row\">{text}</th>"),
                            _ => format!("<td>{text}</td>"),
                        });
                    }
                    o.push_str(if i == 0 { "</tr></thead>\n" } else { "</tr>\n" });
                }
                o.push_str("</tbody>\n</table>\n</div>\n");
            }
        }
    }
    o.push_str("</main>\n</body>\n</html>\n");
    o
}

fn pdf(d: &Doc) -> Result<Vec<u8>, String> {
    let run = |t: &str, bold: bool| json!({ "text": t.chars().map(|c| if c.is_control() { ' ' } else { c }).collect::<String>(), "bold": bold });
    let runs = |w: &Words| Value::Array(w.iter().map(|(t, bold)| run(t, *bold)).collect());
    // In a PDF the title is the document's first heading, so that the levels under it follow.
    let mut blocks = vec![json!({ "kind": "heading", "level": 1, "runs": [run(&d.title, false)] })];
    for b in &d.blocks {
        blocks.push(match b {
            Block::Heading(l, t, id) => json!({ "kind": "heading", "level": l, "runs": [run(t, false)], "id": id }),
            Block::Para(w) => json!({ "kind": "paragraph", "runs": runs(w) }),
            Block::List(items) => json!({ "kind": "list", "ordered": false, "items": items.iter().map(|w| json!([{ "kind": "paragraph", "runs": runs(w) }])).collect::<Vec<_>>() }),
            Block::Table(caption, rows, links) => {
                let rows: Vec<Value> = rows
                    .iter()
                    .zip(links)
                    .map(|(r, link)| {
                        let cell = |(k, c): (usize, &String)| {
                            let mut one = run(c, false);
                            if let (0, Some(l)) = (k, link) {
                                one["link"] = json!(format!("#{l}"));
                            }
                            json!([one])
                        };
                        Value::Array(r.iter().enumerate().map(cell).collect())
                    })
                    .collect();
                json!({ "kind": "table", "header_rows": 1, "rows": rows, "caption": [run(caption, false)] })
            }
        });
    }
    let doc = json!({
        "format": "PDF-DOC-1", "title": d.title, "lang": "en", "creator": format!("OpenStage Access {VERSION}"),
        "page": { "width": 612.0, "height": 792.0, "margin": 54.0 }, "header": "Accessibility report", "bare_first_page": true, "accent": "#14602a", "blocks": blocks
    });
    openstage_pdf::write_json(&doc.to_string(), &|_| None).map(|w| w.pdf).map_err(|e| format!("The PDF could not be made: {e}"))
}

// ---- the spreadsheet and JSON ----

/// One cell. A spreadsheet reads a cell that starts with `=` as a formula, and these words come from people's files.
fn cell(s: &str) -> String {
    let guard = if s.starts_with(['=', '+', '-', '@', '\t', '\r']) { "'" } else { "" };
    format!("\"{guard}{}\"", s.replace('"', "\"\"").replace(['\r', '\n'], " "))
}

fn csv(parts: &[Part]) -> String {
    let row = |cells: &[&str]| cells.iter().map(|c| cell(c)).collect::<Vec<_>>().join(",") + "\r\n";
    // The mark at the start tells a spreadsheet program that the file is UTF-8.
    let mut o = String::from("\u{FEFF}");
    o.push_str(&row(&["File", "Kind", "Severity", "State", "Issue", "Where", "What was found", "What to do", "Times", "Rule", "WCAG", "Section 508", "Repaired copy"]));
    for p in parts {
        let copy = p.copy.as_ref().map_or("", |c| c.name.as_str());
        let mut line = |severity: &str, state: &str, i: &Issue| {
            let wcag = i.wcag.iter().map(|c| c.number.as_str()).collect::<Vec<_>>().join(" ");
            o.push_str(&row(&[&p.name, p.kind_words(), severity, state, &i.title, &i.place, &i.message, &i.fix, &i.count.to_string(), &i.rule, &wcag, i.section508.as_deref().unwrap_or(""), copy]));
        };
        for i in p.copy.iter().flat_map(|c| &c.fixed) {
            line(i.severity.word(), "Repaired in the copy", i);
        }
        for i in &p.issues {
            line(i.severity.word(), "To do", i);
        }
        for m in &p.manual {
            let wcag = m.wcag.iter().map(|c| c.number.as_str()).collect::<Vec<_>>().join(" ");
            let s508 = views::section_508(&m.rule, &m.wcag.iter().map(|c| c.number.clone()).collect::<Vec<_>>());
            o.push_str(&row(&[&p.name, p.kind_words(), Severity::Manual.word(), "To do", &m.title, "", &m.message, "", "1", &m.rule, &wcag, s508.as_deref().unwrap_or(""), copy]));
        }
        if let Some(why) = &p.problem {
            o.push_str(&row(&[&p.name, p.kind_words(), "", "Not checked", "", "", why, "", "", "", "", "", ""]));
        } else if p.issues.is_empty() && p.manual.is_empty() {
            o.push_str(&row(&[&p.name, p.kind_words(), "", "Nothing found", "", "", "", "", "0", "", "", "", copy]));
        }
    }
    o
}

fn as_json(files: &[Entry], parts: &[Part], left_out: &[(String, usize)], made: &Made) -> Value {
    let list: Vec<Value> = files
        .iter()
        .zip(parts)
        .map(|(e, p)| {
            let copy = e.copy.as_ref().zip(p.copy.as_ref()).map(|(c, v)| json!({ "name": v.name, "counts": v.left, "repaired": c.done, "notRepaired": c.skipped, "report": c.checked.report }));
            json!({ "name": p.name, "kind": p.kind, "convertedFromDoc": p.old && e.checked().is_some(), "problem": p.problem, "counts": p.counts, "report": e.checked().map(|c| &c.report), "copy": copy })
        })
        .collect();
    let mut total = Counts::default();
    parts.iter().for_each(|p| total.add(p.counts));
    json!({
        "format": "openstage-access-report", "revision": "1.0", "made": made.iso, "program": { "name": "OpenStage Access", "version": VERSION },
        "counts": total, "leftOut": left_out.iter().map(|(w, n)| json!({ "what": w, "count": n })).collect::<Vec<_>>(), "files": list
    })
}
