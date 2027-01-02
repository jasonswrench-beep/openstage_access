// SPDX-License-Identifier: Apache-2.0
//! Writes a few made-up files with known faults into a new folder, for trying the built program (`app/mac/check.swift`):
//!
//!   cargo run --example samples -- <folder to make>

#[path = "../tests/make/mod.rs"]
mod make;

use make::{docx, page, picture, pptx, text_para};

fn main() -> std::io::Result<()> {
    let Some(folder) = std::env::args_os().nth(1).map(std::path::PathBuf::from) else {
        eprintln!("usage: samples <folder to make>");
        std::process::exit(2);
    };
    // Fails when the folder exists, so no file is ever written over.
    std::fs::create_dir(&folder)?;
    let bold = |words: &str| format!("<w:p><w:r><w:rPr><w:b/><w:sz w:val=\"32\"/></w:rPr><w:t>{words}</w:t></w:r></w:p>");
    let text = |words: &str| text_para("", &words.repeat(12));
    let body = [bold("Course goals"), text("We read and talk. "), bold("Weekly plan"), text("We write each week. "), picture("rId9", "Picture 1", "")].concat();
    std::fs::write(folder.join("A syllabus \u{e9}.docx"), docx(&body))?;
    std::fs::write(folder.join("Deck.pptx"), pptx())?;
    std::fs::write(folder.join("Page.html"), page())?;
    // Only the first bytes of an old Word file: enough to be known as one.
    std::fs::write(folder.join("Very old.doc"), [0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1])
}
