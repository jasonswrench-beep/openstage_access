// SPDX-License-Identifier: Apache-2.0
//! Checks every file in a folder of old .doc files through the computer's own Word, and saves each one's repaired copy
//! in another folder. For trying it by hand on Windows, since GitHub's computers have no Word:
//!
//!     cargo run --example old_docs -- FOLDER FOLDER-FOR-COPIES
//!
//! It prints numbers, never a file's name or words, so its output can be shared.

#[cfg(windows)]
fn main() {
    use openstage_access_core::{session::{call, Shared}, word};
    use serde_json::json;
    use std::{path::PathBuf, time::Instant};

    let folder: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    let [from, to] = folder.as_slice() else { panic!("Name the folder of .doc files, and a folder for the copies.") };
    std::fs::create_dir_all(to).unwrap();
    let s = Shared::with_word(Box::new(word::convert));
    let added = s.add(&[from.clone()]);
    for id in added["added"].as_array().unwrap().iter().filter_map(|i| i.as_u64()) {
        let path = s.path(id, false).unwrap();
        let before = std::fs::read(&path).unwrap();
        let start = Instant::now();
        let f = call(&s, "check", json!({ "id": id })).unwrap();
        let took = start.elapsed().as_secs_f32();
        let same = if std::fs::read(&path).unwrap() == before { "original unchanged" } else { "ORIGINAL CHANGED" };
        if f["state"] != "checked" {
            println!("{id}: {took:.1} s, not checked: {}, {same}, begins {:02x?}, then {:02x?}", f["problem"], before.get(..4), before.get(512..514));
            continue;
        }
        // Everything Access suggests is accepted. What needs a person's own words is refused, and left.
        let issues = call(&s, "issues", json!({ "id": id })).unwrap();
        for i in issues["issues"].as_array().unwrap() {
            let _ = call(&s, "decide", json!({ "id": id, "index": i["index"], "decision": { "is": "repair" } }));
        }
        let copy = match s.save(id, Some(to)) {
            Ok(f) => format!("copy saved with {} repairs, left {}", f.copy.as_ref().map_or(0, |c| c.done), f.copy.as_ref().map_or(json!(null), |c| json!(c.counts))),
            Err(why) => format!("no copy: {why}"),
        };
        let same = if std::fs::read(&path).unwrap() == before { same } else { "ORIGINAL CHANGED" };
        println!("{id}: {took:.1} s, {}, {copy}, {same}", f["counts"]);
    }
    word::finish();
}

#[cfg(not(windows))]
fn main() {
    eprintln!("Old .doc files are read through Word on Windows.");
}
