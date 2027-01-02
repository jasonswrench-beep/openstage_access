// SPDX-License-Identifier: Apache-2.0
import { test } from "node:test";
import assert from "node:assert/strict";
import type { Decision, Issue, Offer } from "./api.ts";
import { addedWords, after, alike, colors, contrast, issueState, keysFor, languageName, n, nextOpen, now, pressed, suggested, unwritten } from "./words.ts";

const offer = (o: Partial<Offer>): Offer => ({ tier: "guided", ask: "nothing", action: "Do it.", ...o }) as Offer;
const issue = (index: number, is: Decision["is"], o: Offer | null = offer({})): Issue => ({ index, offer: o, decision: { is } }) as unknown as Issue;

test("one and many", () => {
  assert.equal(n(1, "error"), "1 error");
  assert.equal(n(0, "error"), "0 errors");
  assert.equal(n(2, "copy", "copies"), "2 copies");
});

test("the next issue that waits is after this one, then round from the top", () => {
  const list = [issue(4, "open"), issue(1, "repair"), issue(7, "open"), issue(2, "open", offer({ tier: "by-hand" })), issue(3, "open", null)];
  assert.equal(nextOpen(list, 4)?.index, 7);
  assert.equal(nextOpen(list, 7)?.index, 4);
  assert.equal(nextOpen([issue(1, "leave"), issue(2, "repair")], 1), null);
});

test("an issue says what will happen to it", () => {
  assert.equal(issueState(issue(1, "open", offer({ ask: "description" })), "docx"), "Needs your words");
  assert.equal(issueState(issue(1, "open"), "docx"), "Needs your OK");
  assert.equal(issueState(issue(1, "repair"), "docx"), "Will be repaired");
  assert.equal(issueState(issue(1, "leave"), "docx"), "Left as it is");
  assert.equal(issueState(issue(1, "open", offer({ tier: "by-hand" })), "docx"), "Repair in Word");
  assert.equal(issueState(issue(1, "open", offer({ tier: "by-hand" })), "pptx"), "Repair in PowerPoint");
  assert.equal(issueState(issue(1, "open", null), "docx"), "");
});

test("what only the person can write is counted", () => {
  assert.equal(unwritten([{ pictures: 0, tables: 0, slides: 0 }]), "");
  assert.equal(unwritten([{ pictures: 1, tables: 0, slides: 0 }]), "1 picture still needs a description");
  assert.equal(unwritten([{ pictures: 1, tables: 1, slides: 0 }, { pictures: 2, tables: 0, slides: 0 }]), "3 pictures still need a description, and 1 table still needs a caption");
  assert.equal(unwritten([{ pictures: 1, tables: 0, slides: 2 }]), "1 picture still needs a description, and 2 slides still need a title");
  assert.equal(unwritten([{ pictures: 1, tables: 1, slides: 1 }]), "1 picture still needs a description, 1 table still needs a caption, and 1 slide still needs a title");
});

test("what the text becomes follows the answer", () => {
  assert.equal(after(offer({ ask: "level", after: "Heading 2: Grading" }), "3"), "Heading 3: Grading");
  assert.equal(after(offer({ ask: "language" }), "es-MX"), languageName("es-MX"));
  assert.match(languageName("es-MX"), /Spanish.*es-MX/);
  assert.equal(languageName("not a tag"), "not a tag");
});

test("contrast is measured as WCAG does", () => {
  assert.deepEqual(colors("#BBBBBB on #FFFFFF"), { text: "#BBBBBB", behind: "#FFFFFF" });
  assert.equal(colors("the same words"), null);
  assert.equal(contrast("#000000", "#FFFFFF"), 21);
  assert.equal(contrast("#767676", "#FFFFFF").toFixed(2), "4.54");
});

test("adding files says what was left out", () => {
  assert.equal(addedWords({ added: [1, 2], already: 1, leftOut: [{ what: "PDF files", count: 3 }] } as never), "2 files added. 1 file was already in the list. Left out: PDF files: 3.");
  assert.equal(addedWords({ added: [], already: 0, leftOut: [] } as never), "No new files to check.");
});

test("a report's time carries this computer's time zone", () => {
  assert.match(now(new Date(2026, 0, 5, 9, 7, 3)).iso, /^2026-01-05T09:07:03[+-]\d\d:\d\d$/);
});

test("only a suggestion that waits and needs no words can be accepted with the others", () => {
  assert.ok(suggested(issue(1, "open")));
  assert.ok(suggested(issue(1, "open", offer({ ask: "level", suggestion: "2" }))));
  for (const i of [issue(1, "leave"), issue(1, "open", null), issue(1, "open", offer({ ask: "description" })), issue(1, "open", offer({ tier: "by-hand" }))]) assert.ok(!suggested(i));
});

test("issues are accepted together only from one that is among them", () => {
  const own = issue(1, "open", offer({ ask: "text" }));
  const two = [issue(2, "open", offer({ ask: "text", suggestion: "Week 1" })), issue(3, "open", offer({ ask: "text", suggestion: "Week 2" }))];
  const all = [own, ...two].map((i) => ({ ...i, rule: "slide-title" }));
  assert.deepEqual(alike(all, all[0]!), []);
  assert.deepEqual(alike(all, all[1]!).map((i) => i.index), [2, 3]);
});

test("shortcuts use Command on a Mac, and Control there still moves the cursor in text", () => {
  const press = (mac: boolean, key: string, held: "ctrl" | "meta" | "", shift = false) => pressed(mac, { key, ctrlKey: held === "ctrl", metaKey: held === "meta", shiftKey: shift });
  assert.equal(press(false, "s", "ctrl"), "Control+S");
  assert.equal(press(true, "s", "meta"), "Control+S");
  assert.equal(press(true, "o", "meta", true), "Control+Shift+O");
  assert.equal(press(true, "e", "ctrl"), "E");
  assert.equal(press(true, "r", "meta"), "F5");
  assert.equal(press(false, "r", "ctrl"), "Control+R");
  assert.equal(press(false, "F6", "", true), "Shift+F6");
  assert.deepEqual([keysFor(false, "Control+E"), keysFor(true, "Control+Shift+O"), keysFor(true, "F5")], ["Control+E", "Meta+Shift+O", "Meta+R F5"]);
});
