// SPDX-License-Identifier: Apache-2.0
// The parts of tools/build-installer.mjs that decide whether a build may be signed and what it may carry.
import { test } from "node:test";
import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { folderFlags, namingFolders, notTagged, privateFolders, releaseNotes, versions, webviewMode } from "./build-installer.mjs";

test("the version is the same in tauri.conf.json, both Cargo.toml files and package.json", () => {
  const found = Object.values(versions());
  assert.equal(found.length, 4);
  assert.ok(found[0], "tauri.conf.json has a version");
  for (const v of found) assert.equal(v, found[0]);
});

test("a signed build needs a clean tree and HEAD on the release tag", () => {
  const clean = { ok: true, out: "" };
  assert.equal(notTagged("v0.6.0", clean, { ok: true, out: "v0.6.0" }), null);
  assert.match(notTagged("v0.6.0", { ok: true, out: "?? handoff/" }, { ok: true, out: "v0.6.0" }), /uncommitted or untracked/);
  assert.match(notTagged("v0.6.0", { ok: true, out: " M CLAUDE.md" }, { ok: true, out: "v0.6.0" }), /CLAUDE\.md/);
  assert.match(notTagged("v0.6.0", clean, { ok: false, out: "" }), /not tagged v0\.6\.0/);
  assert.match(notTagged("v0.6.0", clean, { ok: true, out: "v0.5.0" }), /it is tagged v0\.5\.0/);
  assert.match(notTagged("v0.6.0", { ok: false, out: "" }, { ok: true, out: "v0.6.0" }), /could not say/);
});

test("a signed build needs the version's release notes", () => {
  const work = mkdtempSync(join(tmpdir(), "access-notes-"));
  try {
    assert.deepEqual(releaseNotes("0.6.0", work), { path: "docs/release-notes/0.6.0.md", written: false });
    mkdirSync(join(work, "docs", "release-notes"), { recursive: true });
    const file = join(work, "docs", "release-notes", "0.6.0.md");
    writeFileSync(file, "\n");
    assert.equal(releaseNotes("0.6.0", work).written, false);
    writeFileSync(file, "What is new.\n");
    assert.equal(releaseNotes("0.6.0", work).written, true);
  } finally {
    rmSync(work, { recursive: true, force: true });
  }
});

test("the web view's setup must be carried in the installer, not downloaded", () => {
  const script = '!if "${INSTALLWEBVIEW2MODE}" == "downloadBootstrapper"\n!endif\n!define INSTALLWEBVIEW2MODE "embedBootstrapper"\n';
  assert.equal(webviewMode(script), "embedBootstrapper");
  assert.equal(webviewMode('!define INSTALLWEBVIEW2MODE "downloadBootstrapper"\n'), "downloadBootstrapper");
  assert.equal(webviewMode("nothing here"), null);
});

test("Rust is told to leave out the user folder, Rust's folders and this repository, broadest first", () => {
  const flags = folderFlags("C:\\Users\\someone", {}, "C:\\Dev\\Access");
  assert.deepEqual(flags, [
    "--remap-path-prefix=C:\\Users\\someone=/home",
    "--remap-path-prefix=C:\\Users\\someone\\.cargo=/cargo",
    "--remap-path-prefix=C:\\Users\\someone\\.rustup=/rustup",
    "--remap-path-prefix=C:\\Dev\\Access=/openstage-access",
    "-Clink-arg=/PDBALTPATH:%_PDB%",
  ]);
});

test("the folders no program may name: the user's, the repository, and the folder it is in unless that is a drive", () => {
  assert.deepEqual(privateFolders("C:\\Users\\someone", "C:\\Dev\\Access"), ["C:\\Users\\someone", "C:\\Dev\\Access", "C:\\Dev"]);
  assert.deepEqual(privateFolders("C:\\Users\\someone", "D:\\Access"), ["C:\\Users\\someone", "D:\\Access"]);
});

test("a program that names such a folder is found, as text or UTF-16, with either slash", () => {
  const work = mkdtempSync(join(tmpdir(), "access-build-test-"));
  try {
    const plain = join(work, "a.exe");
    const wide = join(work, "b.dll");
    const slash = join(work, "c.exe");
    const odd = join(work, "odd.exe");
    const clean = join(work, "d.exe");
    writeFileSync(plain, "panic at C:\\Users\\Someone\\.cargo\\x.rs");
    writeFileSync(wide, Buffer.from("C:\\USERS\\SOMEONE\\file", "utf16le"));
    writeFileSync(slash, "c:/users/someone/src");
    writeFileSync(odd, Buffer.concat([Buffer.from([0]), Buffer.from("C:\\Dev\\x.rs", "utf16le")]));
    writeFileSync(clean, "/cargo/registry/x.rs");
    assert.deepEqual(namingFolders([plain, wide, slash, odd, clean], ["C:\\Users\\someone", "C:\\Dev"]), [plain, wide, slash, odd]);
  } finally {
    rmSync(work, { recursive: true, force: true });
  }
});
