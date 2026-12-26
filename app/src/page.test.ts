// SPDX-License-Identifier: Apache-2.0
// The rules every part of the window keeps: the version is the same everywhere, nothing on the page can reach the
// network, and no words are written with a style attribute the content policy would refuse.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";

const read = (path: string) => readFileSync(new URL(path, import.meta.url), "utf8");
const sources = readdirSync(new URL(".", import.meta.url)).filter((f) => f.endsWith(".ts") && !f.endsWith(".test.ts"));

test("the version is the same everywhere", () => {
  const version = JSON.parse(read("../package.json")).version;
  assert.equal(JSON.parse(read("../src-tauri/tauri.conf.json")).version, version);
  for (const path of ["../src-tauri/Cargo.toml", "../../core/Cargo.toml"]) assert.equal(/^version = "(.*)"/m.exec(read(path))![1], version, path);
});

test("the page may load only its own files", () => {
  const csp: string = JSON.parse(read("../src-tauri/tauri.conf.json")).app.security.csp;
  assert.match(csp, /default-src 'none'/);
  assert.doesNotMatch(csp, /unsafe|\*|https:/);
});

test("nothing is put on the page as markup, or styled by attribute", () => {
  // The icons are this file's own fixed drawings.
  for (const f of sources.filter((s) => s !== "icons.ts")) assert.doesNotMatch(read(`./${f}`), /innerHTML|insertAdjacentHTML|outerHTML|style: "|setAttribute\("style"/, f);
});

test("every command the program has is allowed, and nothing else is", () => {
  const asked = [.../generate_handler!\[([^\]]*)\]/s.exec(read("../src-tauri/src/lib.rs"))![1]!.matchAll(/\w+/g)].map((m) => `allow-${m[0].replaceAll("_", "-")}`);
  const allowed: string[] = JSON.parse(read("../src-tauri/capabilities/default.json")).permissions;
  assert.deepEqual(allowed.filter((p) => p.startsWith("allow-")).sort(), asked.sort());
  assert.deepEqual(allowed.filter((p) => !p.startsWith("allow-")), ["core:event:allow-listen", "core:event:allow-unlisten", "core:window:allow-destroy"]);
});
