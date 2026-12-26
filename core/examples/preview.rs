// SPDX-License-Identifier: Apache-2.0
//! The window's calls without the window, for trying it in a browser (`app/dev-server.mjs`). It reads one call a line
//! and answers each with one line, both JSON. The file boxes are played by what the command line names:
//!
//!   cargo run --example preview -- <file or folder to choose> <folder to save reports in>

use openstage_access_core::report::{Format, Made};
use openstage_access_core::session::{call, Shared};
use serde::Deserialize;
use serde_json::{json, Value};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};

#[derive(Default, Deserialize)]
#[serde(default)]
struct Report {
    ids: Option<Vec<u64>>,
    format: Option<Format>,
    made: Made,
}

fn main() {
    let paths: Vec<PathBuf> = std::env::args().skip(1).map(PathBuf::from).collect();
    let [chosen, out] = paths.as_slice() else {
        eprintln!("usage: preview <file or folder to choose> <folder to save reports in>");
        std::process::exit(2);
    };
    let s = Shared::default();
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        let ask: Value = serde_json::from_str(&line).unwrap_or_default();
        let args = ask["args"].clone();
        let answer = match ask["name"].as_str().unwrap_or("") {
            "choose_files" => Ok(s.add(&if chosen.is_dir() { files_in(chosen) } else { vec![chosen.clone()] })),
            "choose_folder" => Ok(s.add(std::slice::from_ref(chosen))),
            "save_report" => save_report(&s, out, args),
            "save_in" => s.save(args["id"].as_u64().unwrap_or(0), Some(out)).map(|v| json!(v)),
            "open_file" | "show_file" => s.path(args["id"].as_u64().unwrap_or(0), args["copy"] == true).map(|_| Value::Null),
            name => call(&s, name, args),
        };
        let v = match answer {
            Ok(v) => json!({ "ok": v }),
            Err(e) => json!({ "error": e }),
        };
        println!("{v}");
        let _ = std::io::stdout().flush();
    }
}

fn files_in(dir: &Path) -> Vec<PathBuf> {
    let mut f: Vec<PathBuf> = std::fs::read_dir(dir).map(|d| d.filter_map(|e| Some(e.ok()?.path())).filter(|p| p.is_file()).collect()).unwrap_or_default();
    f.sort();
    f
}

fn save_report(s: &Shared, out: &Path, args: Value) -> Result<Value, String> {
    let a: Report = serde_json::from_value(args).map_err(|e| e.to_string())?;
    let format = a.format.unwrap_or(Format::Html);
    let name = s.report_name(a.ids.as_deref(), format);
    std::fs::write(out.join(&name), s.report(a.ids.as_deref(), format, &a.made)?).map_err(|e| e.to_string())?;
    Ok(json!(name))
}
