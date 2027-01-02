// SPDX-License-Identifier: Apache-2.0
// The window: the files on the left, the chosen file's issues in the middle, and the chosen issue on the right.

import { api, onClose, onDrop, wrong, type Added, type Context, type Decision, type FileView, type Format, type Issue, type Issues } from "./api.ts";
import { issueDetail, manualDetail } from "./detail.ts";
import { box, button, confirm, h, onMac } from "./dom.ts";
import { icon } from "./icons.ts";
import { Listbox } from "./listbox.ts";
import { addedWords, alike, counts, fileState, issueState, KIND, n, nextOpen, now, needsWords, pressed, SEVERITY, suggested, unwritten } from "./words.ts";

declare const __VERSION__: string;

const byId = (id: string) => document.getElementById(id)!;
const main = byId("main");

let files: FileView[] = [];
let shown: number | null = null;
let found: Issues | null = null;
/** The chosen issue: `i` and its number, or `m` and the place of a manual check. */
let issueId: string | null = null;
let context: Context | null = null;
/** A folder scan or a check that is under way, and whether the person asked it to stop. */
let work: { words: string; done: number; of: number; stop: boolean } | null = null;

function say(words: string): void {
  byId("status").textContent = words;
}
const file = (): FileView | null => files.find((f) => f.id === shown) ?? null;
function put(f: FileView): void {
  files = files.map((old) => (old.id === f.id ? f : old));
  if (found?.file.id === f.id) found.file = f;
}

// ---- the panels, made once ----

const fileList = new Listbox("file", "files-title", (id) => void openFile(Number(id)));
const issueList = new Listbox("issue", "issues-title", (id) => void openIssue(id));
const fileTools = h("div", { class: "tools" });
const issueTools = h("div", { class: "tools" });
const issueNote = h("div", { class: "note" });
const issueTitle = h("h2", { id: "issues-title", tabindex: "-1" }, "Issues");
const detail = h("section", { class: "panel panel--detail", "aria-label": "The chosen issue", id: "detail" });
const panels = h(
  "div",
  { class: "panels" },
  h("section", { class: "panel panel--files", "aria-labelledby": "files-title" }, h("h2", { id: "files-title" }, "Files"), fileTools, fileList.element),
  h("section", { class: "panel panel--issues", "aria-labelledby": "issues-title" }, issueTitle, issueTools, issueNote, issueList.element),
  detail,
);

function welcome(): HTMLElement {
  return h(
    "div",
    { class: "welcome" },
    h("h1", {}, "Find and fix accessibility issues"),
    h("p", {}, "Access checks Word, PowerPoint and HTML files, explains each issue in plain words, and makes repaired copies of Word and PowerPoint files."),
    h("div", { class: "row" }, button("Add files\u2026", () => void addFiles(), { primary: true, icon: "file" }), button("Check a folder\u2026", () => void scanFolder(), { icon: "folder" })),
    h("p", {}, "You can also drop files or folders on this window."),
    h("p", { class: "muted" }, "Everything happens on this computer. Your files are never sent anywhere, and the originals are never changed."),
    h("p", { class: "muted" }, `Version ${__VERSION__}`),
  );
}

// ---- drawing ----

function drawShell(): void {
  const any = files.some((f) => f.state !== "waiting");
  const report = button("Report\u2026", () => void saveReport(), { class: "shell-button", icon: "report", keys: "Control+E" });
  report.disabled = !any;
  const focused = document.activeElement?.closest("#shell-actions") ? [...byId("shell-actions").children].indexOf(document.activeElement) : -1;
  byId("shell-actions").replaceChildren(
    button("Add files\u2026", () => void addFiles(), { class: "shell-button", icon: "file", keys: "Control+O" }),
    button("Check a folder\u2026", () => void scanFolder(), { class: "shell-button", icon: "folder", keys: "Control+Shift+O" }),
    report,
  );
  if (focused >= 0) (byId("shell-actions").children[focused] as HTMLElement).focus();
}

/** No file is chosen any more, so nothing of the last one stays on the page. */
function letGo(): void {
  shown = null;
  found = null;
  context = null;
  issueId = null;
  drawDetail();
}

function draw(): void {
  if (files.length === 0) {
    drawShell();
    main.replaceChildren(welcome());
    return;
  }
  if (!panels.isConnected) main.replaceChildren(h("h1", { class: "visually-hidden" }, "OpenStage Access"), panels);
  drawFiles();
  drawIssues();
}

function drawFiles(): void {
  drawShell();
  const option = (f: FileView) => {
    const state = f.state === "failed" ? "failed" : f.state === "waiting" ? "waiting" : f.counts.errors ? "error" : f.counts.warnings ? "warning" : "ok";
    const mark = state === "waiting" ? null : icon(state === "failed" ? "error" : state);
    return {
      id: String(f.id),
      text: f.name,
      content: [
        h("span", { class: "option-title" }, f.name),
        f.folder ? h("span", { class: "option-small" }, f.folder) : null,
        h("span", { class: `option-state option-state--${state}` }, mark, fileState(f)),
        f.copy ? h("span", { class: "option-state option-state--ok" }, icon("save"), f.upToDate ? "Repaired copy saved" : "Copy saved; new answers since") : null,
        // A copy with undescribed pictures is not finished, and must not look so.
        f.copy && unwritten([f]) ? h("span", { class: "option-state option-state--warning" }, icon("warning"), unwritten([f])) : null,
      ].filter((x) => x !== null),
    };
  };
  const tools: Node[] = [];
  if (work) {
    const bar = h("progress", { max: String(work.of), "aria-label": work.words });
    bar.value = work.done;
    tools.push(h("p", { class: "work" }, `${work.words}: ${work.done} of ${work.of}`), bar, button("Stop", stop, { class: "button button--small" }));
  } else {
    const ready = files.filter((f) => f.chosen > 0 && !f.upToDate);
    if (ready.length > 1) tools.push(button(`Save ${ready.length} repaired copies`, () => void saveAll(ready.map((f) => f.id)), { icon: "save", class: "button button--small" }));
    if (files.some((f) => f.state === "waiting")) tools.push(button("Check the rest", () => void checkAll(), { class: "button button--small" }));
    tools.push(button("Clear the list", () => void clear(), { class: "button button--small" }));
  }
  // The focus is not lost when the tools change under it.
  const had = fileTools.contains(document.activeElement);
  fileTools.replaceChildren(...tools);
  if (had) (fileTools.querySelector("button") ?? fileList.element).focus();
  fileList.show([{ options: files.map(option) }], shown === null ? null : String(shown));
}

function drawIssues(): void {
  const f = file();
  issueTitle.textContent = f ? f.name : "Issues";
  const note: Node[] = [];
  const tools: Node[] = [];
  const had = issueTools.contains(document.activeElement);
  if (!f) {
    note.push(h("p", { class: "muted" }, "Choose a file to see its issues."));
  } else if (f.state === "waiting") {
    note.push(h("p", { class: "muted" }, "This file has not been checked yet."));
  } else if (f.state === "failed") {
    note.push(h("p", { class: "problem" }, f.problem ?? ""));
  } else {
    note.push(h("p", {}, `${f.old ? "Word, older .doc" : KIND[f.kind]}. ${counts(f.counts)}, ${n(f.counts.manual, "manual check")}.`));
    if (f.noRepair) note.push(h("p", { class: "muted" }, f.noRepair));
    if (f.kind !== "html" && !f.noRepair) {
      const waiting = f.open > 0 ? `${n(f.open, "issue")} still ${f.open === 1 ? "waits" : "wait"} for your answer.` : f.chosen + f.byHand > 0 ? "Every repair Access can make has an answer." : "";
      const save = button(f.chosen > 0 ? `Save a repaired copy (${n(f.chosen, "repair")})` : "Save a repaired copy", () => void saveCopy(), { primary: true, icon: "save", keys: "Control+S" });
      save.disabled = f.chosen === 0 || f.upToDate || work !== null;
      tools.push(save);
      if (f.suggested > 1) tools.push(button(`Accept all ${f.suggested} suggestions\u2026`, () => void acceptAll()));
      if (waiting) note.push(h("p", { class: "muted" }, waiting));
    }
    if (f.copy) note.push(copyNote(f));
  }
  if (f && f.state !== "waiting") tools.push(button("Check again", () => void checkAgain(), { class: "button", keys: "F5" }));
  if (f) tools.push(button("Remove from the list", () => void removeFile()));
  issueTools.replaceChildren(...tools);
  if (had) ((issueTools.querySelector("button:not(:disabled)") as HTMLElement | null) ?? issueTitle).focus();
  issueNote.replaceChildren(...note);

  const groups = (["error", "warning"] as const).map((severity) => {
    const mine = found?.issues.filter((i) => i.severity === severity) ?? [];
    const option = (i: Issue) => {
      const state = issueState(i, file()!.kind);
      return {
        id: `i${i.index}`,
        text: i.title,
        content: [
          h("span", { class: "option-title" }, i.title),
          h("span", { class: "option-small" }, [i.where, i.words.split("\n")[0]].filter(Boolean).join(": ") + (i.count > 1 ? ` (${i.count} places)` : "")),
          state ? h("span", { class: `option-state option-state--${i.decision.is}` }, i.decision.is === "open" ? null : icon("ok"), state) : null,
        ].filter((x) => x !== null),
      };
    };
    return { title: `${SEVERITY[severity].many} (${mine.length})`, options: mine.map(option) };
  });
  const manual = { title: `Manual checks (${found?.manual.length ?? 0})`, options: (found?.manual ?? []).map((m, k) => ({ id: `m${k}`, text: m.title, content: [h("span", { class: "option-title" }, m.title)] })) };
  issueList.show([...groups, manual], issueId);
  issueList.element.hidden = !found;
}

function copyNote(f: FileView): HTMLElement {
  const c = f.copy!;
  const skipped = c.skipped.map((s) => h("li", {}, h("strong", {}, `${s.title}: `), s.reason));
  return h(
    "div",
    { class: "copy", role: "group", "aria-label": "The repaired copy" },
    h("p", {}, h("strong", {}, `Saved: ${c.name}. `), `${n(c.done, "repair")} made. Still to do in it: ${counts(c.counts)}, ${n(c.counts.manual, "manual check")}.`),
    skipped.length ? h("p", {}, `${n(skipped.length, "repair")} could not be made:`) : null,
    skipped.length ? h("ul", {}, ...skipped) : null,
    h(
      "div",
      { class: "row" },
      button("Open the copy", () => void openInProgram(true), { class: "button button--small" }),
      button("Show it in its folder", () => void act(() => api.showFile(f.id, true)), { class: "button button--small" }),
      button("Go on with the copy", () => void goOn(), { class: "button button--small" }),
    ),
  );
}

function drawDetail(): void {
  const f = file();
  const issue = chosenIssue();
  const m = issueId?.startsWith("m") ? found?.manual[Number(issueId.slice(1))] : undefined;
  if (f && issue) {
    detail.replaceChildren(...issueDetail(issue, f, context, alike(found!.issues, issue).length, { decide, acceptLike: () => void acceptLike(), open: (copy) => void openInProgram(copy), step }));
  } else if (m) {
    detail.replaceChildren(...manualDetail(m));
  } else if (found && found.issues.length === 0) {
    detail.replaceChildren(h("p", { class: "muted" }, "No errors or warnings were found in this file. The manual checks are still yours to make."));
  } else {
    detail.replaceChildren(h("p", { class: "muted" }, found ? "Choose an issue to see it here." : ""));
  }
  if (found && found.limits.length > 0) {
    detail.append(h("details", { class: "part" }, h("summary", {}, "What was not checked in this file"), h("ul", {}, ...found.limits.map((l) => h("li", {}, l)))));
  }
  detail.scrollTop = 0;
}

const chosenIssue = (): Issue | null => (issueId?.startsWith("i") ? found?.issues.find((i) => `i${i.index}` === issueId) ?? null : null);
/** The issues in the order the list shows them. */
const inOrder = (): Issue[] => (["error", "warning"] as const).flatMap((s) => found?.issues.filter((i) => i.severity === s) ?? []);

// ---- choosing ----

/** Runs something that may fail, and says why when it does. */
async function act<T>(what: () => Promise<T>): Promise<T | null> {
  try {
    return await what();
  } catch (e) {
    say(wrong(e));
    return null;
  }
}

async function openFile(id: number, issue: string | null = null): Promise<void> {
  shown = id;
  found = null;
  context = null;
  issueId = null;
  const f = file();
  if (f?.state === "checked") {
    const got = await act(() => api.issues(id));
    // Another file was chosen while this one was read.
    if (shown !== id) return;
    found = got;
    if (got) put(got.file);
  }
  drawFiles();
  drawIssues();
  const first = issue ?? (inOrder()[0] ? `i${inOrder()[0]!.index}` : null);
  if (first) await openIssue(first);
  else drawDetail();
}

async function openIssue(id: string): Promise<void> {
  const from = shown;
  issueId = id;
  context = null;
  const issue = chosenIssue();
  if (from !== null && issue) {
    const got = await api.context(from, issue.index).catch((e: unknown) => (say(wrong(e)), null));
    if (shown !== from || issueId !== id) return;
    context = got;
  }
  drawIssues();
  issueList.reveal();
  drawDetail();
}

function step(by: 1 | -1): void {
  const list = inOrder();
  const at = list.findIndex((i) => `i${i.index}` === issueId);
  const next = list[at + by];
  if (!next) return say(by === 1 ? "This is the last issue." : "This is the first issue.");
  void openIssue(`i${next.index}`).then(() => byId("detail-title").focus());
}

// ---- answers ----

function take(got: { file: FileView; issue: Issue }): void {
  put(got.file);
  if (found) found.issues = found.issues.map((i) => (i.index === got.issue.index ? got.issue : i));
}

/** After an answer: on to the next issue that waits for one. */
async function onward(from: number, words: string): Promise<void> {
  drawFiles();
  const next = nextOpen(inOrder(), from);
  if (next) {
    await openIssue(`i${next.index}`);
    byId("detail-title").focus();
    say(`${words} Next: ${next.title}.`);
  } else {
    drawIssues();
    drawDetail();
    (document.getElementById("detail-title") ?? issueTitle).focus();
    say(`${words} Every repair Access can make has an answer.${file()?.chosen ? " Save the repaired copy when you are ready." : ""}`);
  }
}

async function decide(decision: Decision): Promise<string | null> {
  const [id, issue] = [shown, chosenIssue()];
  if (id === null || !issue) return null;
  try {
    const got = await api.decide(id, issue.index, decision);
    if (shown !== id) return null;
    take(got);
    await onward(issue.index, decision.is === "leave" ? "Left as it is." : "Accepted.");
    return null;
  } catch (e) {
    return wrong(e);
  }
}

async function acceptLike(): Promise<void> {
  const [id, issue] = [shown, chosenIssue()];
  if (id === null || !issue) return;
  const all = alike(found!.issues, issue);
  if (all.length === 0) return;
  // Guided repairs are shown before they are accepted, all of them.
  const rows = all.map((i) => h("tr", {}, h("td", {}, i.offer!.before || i.where), h("td", {}, i.offer!.after || i.offer!.action)));
  const table = h("div", { class: "scroll scroll--tall", tabindex: "0", role: "region", "aria-label": "The repairs" }, h("table", {}, h("thead", {}, h("tr", {}, h("th", { scope: "col" }, "Now"), h("th", { scope: "col" }, "After the repair"))), h("tbody", {}, ...rows)));
  // Issues of one kind can have different repairs. Then only the table says what each one is.
  const words = all.every((i) => i.offer!.action === issue.offer!.action) ? issue.offer!.action : "These repairs are not all the same. Look through them first.";
  const yes = await box(`Accept these ${all.length} repairs?`, [h("p", {}, words), table], `Accept all ${all.length}`, "Go back", () => true);
  if (!yes) return;
  const got = await act(() => api.acceptLike(id, issue.index));
  if (!got || shown !== id) return;
  const fresh = await act(() => api.issues(id));
  if (!fresh || shown !== id) return;
  found = fresh;
  put(fresh.file);
  await onward(issue.index, `${n(got.accepted, "repair")} accepted.`);
}

/** Accepts every suggestion in the file. They are all shown first, and each can still be changed after. */
async function acceptAll(): Promise<void> {
  const id = shown;
  if (id === null || !found || busy()) return;
  const all = found.issues.filter(suggested);
  if (all.length === 0) return;
  const rows = all.map((i) => h("tr", {}, h("td", {}, i.title), h("td", {}, i.offer!.before || i.where), h("td", {}, i.offer!.after || i.offer!.action)));
  const head = ["Issue", "Now", "After the repair"].map((t) => h("th", { scope: "col" }, t));
  const table = h("div", { class: "scroll scroll--tall", tabindex: "0", role: "region", "aria-label": "The suggestions" }, h("table", {}, h("thead", {}, h("tr", {}, ...head)), h("tbody", {}, ...rows)));
  const words = "Look through them first: a suggestion can be wrong. You can still change or leave each one before you save. Issues that need your own words, such as descriptions of pictures, go on waiting.";
  if (!(await box(`Accept all ${all.length} suggestions?`, [h("p", {}, words), table], `Accept all ${all.length}`, "Go back", () => true))) return;
  const got = await act(() => api.acceptAll(id));
  const fresh = got && shown === id ? await act(() => api.issues(id)) : null;
  if (!got || !fresh || shown !== id) return;
  found = fresh;
  put(fresh.file);
  await onward(chosenIssue()?.index ?? -1, `${n(got.accepted, "suggestion")} accepted.`);
}

// ---- files ----

async function addFiles(): Promise<void> {
  if (busy()) return;
  const added = await act(api.chooseFiles);
  if (added) await took(added);
}

async function took(added: Added): Promise<void> {
  files = (await act(api.list)) ?? files;
  draw();
  say(addedWords(added));
  if (added.added.length === 0) return;
  await checkAll(added.added, addedWords(added));
}

function busy(): boolean {
  if (work) say("Wait until this is done, or stop it first.");
  return work !== null;
}

function stop(): void {
  if (work) work.stop = true;
  say("Stopping after this file.");
}

/** Does one thing to each file in turn, with the progress shown. False when the person stopped it. */
async function each(ids: number[], words: string, what: (id: number) => Promise<unknown>): Promise<boolean> {
  const mine = { words, done: 0, of: ids.length, stop: false };
  work = mine;
  drawFiles();
  try {
    for (const id of ids) {
      if (mine.stop) return false;
      await what(id);
      mine.done++;
      drawFiles();
    }
  } finally {
    work = null;
    drawFiles();
    if (found) drawIssues();
  }
  return true;
}

async function checkAll(ids = files.filter((f) => f.state === "waiting").map((f) => f.id), before = ""): Promise<boolean> {
  if (busy()) return false;
  const first = shown === null ? ids[0] : undefined;
  const all = await each(ids, "Checking", async (id) => {
    const f = await act(() => api.check(id));
    if (f) put(f);
    if (id === first && shown === null) await openFile(id);
    else if (id === shown) await openFile(id);
  });
  const mine = files.filter((f) => ids.includes(f.id) && f.state !== "waiting");
  const errors = mine.reduce((sum, f) => sum + f.counts.errors, 0);
  const warnings = mine.reduce((sum, f) => sum + f.counts.warnings, 0);
  const failed = mine.filter((f) => f.state === "failed").length;
  say(`${before ? `${before} ` : ""}${all ? "" : "Stopped. "}${n(mine.length - failed, "file")} checked: ${n(errors, "error")}, ${n(warnings, "warning")}.${failed ? ` ${n(failed, "file")} could not be checked.` : ""}`);
  return all;
}

async function checkAgain(): Promise<void> {
  const id = shown;
  if (id === null || busy()) return;
  const f = await act(() => api.check(id));
  if (!f) return;
  put(f);
  await openFile(id);
  say(f.state === "failed" ? `${f.name} could not be checked. ${f.problem ?? ""}` : `${f.name} was checked again: ${counts(f.counts)}.`);
}

async function removeFile(): Promise<void> {
  const f = file();
  if (!f || busy()) return;
  if (f.unsaved && !(await confirm("Remove this file from the list?", "Your answers for it have not been saved in a repaired copy, and will be lost. The file itself stays where it is.", "Remove it", "Keep it"))) return;
  const at = files.findIndex((x) => x.id === f.id);
  await act(() => api.remove(f.id));
  files = files.filter((x) => x.id !== f.id);
  letGo();
  const next = files[Math.min(at, files.length - 1)];
  draw();
  if (next) {
    await openFile(next.id);
    fileList.focus();
  } else main.querySelector("button")?.focus();
  say(`${f.name} was removed from the list.`);
}

async function clear(): Promise<void> {
  if (busy()) return;
  if (files.some((f) => f.unsaved) && !(await confirm("Clear the list?", "Some of your answers have not been saved in a repaired copy, and will be lost. The files themselves stay where they are.", "Clear the list", "Keep it"))) return;
  await act(api.clear);
  files = [];
  letGo();
  draw();
  main.querySelector("button")?.focus();
  say("The list is empty.");
}

async function openInProgram(copy: boolean): Promise<void> {
  const id = shown;
  if (id !== null) await act(() => api.openFile(id, copy));
}

/** Puts the repaired copy in the list and opens it there. */
async function goOn(): Promise<void> {
  const id = shown;
  if (id === null || busy()) return;
  const got = await act(() => api.openCopy(id));
  if (!got) return;
  files = (await act(api.list)) ?? files;
  const f = await act(() => api.check(got.id));
  if (f) put(f);
  await openFile(got.id);
  issueTitle.focus();
  say(`${file()?.name ?? "The copy"} is in the list. The first file stays as it was.`);
}

// ---- saving ----

/** What each file still waited for when the person chose to save it anyway, so that the same is not asked twice. */
const savedWithout = new Map<number, string>();

async function saveCopy(): Promise<void> {
  const f = file();
  if (!f || busy() || f.chosen === 0 || f.upToDate) return;
  // A copy with undescribed pictures looks finished and is not. Access never makes the words up, so it asks for them.
  const waits = unwritten([f]);
  if (waits && savedWithout.get(f.id) !== waits) {
    const why = `${waits}. A repaired copy without them still has barriers, and campus checkers are likely to flag it. Only you can write them. A picture that is only for looks can be marked as decorative.`;
    if (!(await confirm("Save without your words?", why, "Save anyway", "Write them now"))) {
      const first = shown === f.id ? inOrder().find(needsWords) : undefined;
      if (!first) return;
      await openIssue(`i${first.index}`);
      byId("detail-title").focus();
      return say(`Not saved yet. This one needs your words: ${first.title}.`);
    }
    savedWithout.set(f.id, waits);
  }
  let saved: FileView | null = null;
  try {
    saved = await api.save(f.id);
  } catch (e) {
    const why = wrong(e);
    // Only a folder that refuses has another way out.
    if (!why.startsWith("Nothing could be saved in")) return say(why);
    if (!(await confirm("The copy could not be saved beside the original", why, "Choose another folder\u2026", "Cancel"))) return;
    saved = await act(() => api.saveIn(f.id));
  }
  if (!saved) return;
  put(saved);
  draw();
  drawDetail();
  issueTitle.focus();
  const c = saved.copy!;
  say(`Saved ${c.name} with ${n(c.done, "repair")}.${c.skipped.length ? ` ${n(c.skipped.length, "repair")} could not be made.` : ""}${waits ? ` ${waits}.` : ""} The original was not changed.`);
}

/** Saves a copy of each file that has repairs chosen. Gives how many were saved, and what went wrong. */
async function saveCopies(ids: number[]): Promise<{ saved: number; problems: string[]; all: boolean }> {
  let saved = 0;
  const problems: string[] = [];
  const all = await each(ids, "Saving repaired copies", async (id) => {
    try {
      put(await api.save(id));
      saved++;
    } catch (e) {
      problems.push(`${files.find((f) => f.id === id)?.name ?? "A file"}: ${wrong(e)}`);
    }
  });
  drawIssues();
  return { saved, problems, all };
}

async function saveAll(ids: number[]): Promise<void> {
  if (busy()) return;
  const mine = files.filter((f) => ids.includes(f.id));
  const open = mine.reduce((sum, f) => sum + f.open, 0);
  const waits = unwritten(mine);
  const detailWords = `Each copy goes beside its original and holds the repairs that need no asking and the ones you accepted.${open > 0 ? ` ${n(open, "issue")} without an answer will be left as ${open === 1 ? "it is" : "they are"}.` : ""}${waits ? ` ${waits}, and only you can write them.` : ""}`;
  if (!(await confirm(`Save ${ids.length} repaired copies?`, detailWords, "Save the copies", "Not now"))) return;
  const { saved, problems } = await saveCopies(ids);
  say(`${n(saved, "repaired copy", "repaired copies")} saved.`);
  if (problems.length > 0) await tell("Some copies could not be saved", problems);
}

async function tell(title: string, lines: string[]): Promise<void> {
  await box(title, [h("ul", { class: "scroll scroll--tall", tabindex: "0" }, ...lines.map((l) => h("li", {}, l)))], "OK", null, () => true);
}

const FORMATS: { id: Format; words: string }[] = [
  { id: "html", words: "Web page (HTML)" },
  { id: "pdf", words: "PDF" },
  { id: "csv", words: "Spreadsheet (CSV)" },
  { id: "json", words: "JSON, for other programs" },
];

function choice(type: "radio" | "checkbox", name: string, value: string, words: string, on: boolean): HTMLElement {
  const input = h("input", { type, name, value, id: `${name}-${value}` });
  input.checked = on;
  return h("div", { class: "check" }, input, h("label", { for: `${name}-${value}` }, words));
}
const chosen = (name: string): string[] => [...document.querySelectorAll<HTMLInputElement>(`dialog input[name="${name}"]:checked`)].map((i) => i.value);

async function saveReport(): Promise<void> {
  if (busy() || !files.some((f) => f.state !== "waiting")) return;
  const f = file();
  const about = h("fieldset", {}, h("legend", {}, "What it covers"), choice("radio", "scope", "all", `All ${n(files.length, "file")} in the list, with a summary`, files.length > 1 || !f), f && f.state !== "waiting" ? choice("radio", "scope", "one", `Only ${f.name}`, files.length === 1) : null);
  const kind = h("fieldset", {}, h("legend", {}, "Kind of file"), ...FORMATS.map((k) => choice("radio", "format", k.id, k.words, k.id === "html")));
  const answer = await box("Save a report", [about, kind], "Save\u2026", "Cancel", () => ({ one: chosen("scope")[0] === "one", format: chosen("format")[0] as Format }));
  if (!answer) return;
  const name = await act(() => api.saveReport(answer.one && f ? [f.id] : null, answer.format, now()));
  if (name) say(`Saved ${name}.`);
}

/** A folder scan that needs nobody: check everything, save the repaired copies that were asked for, and write the reports. */
async function scanFolder(): Promise<void> {
  if (busy()) return;
  const repairs = h(
    "fieldset",
    {},
    h("legend", {}, "Repaired copies of Word and PowerPoint files"),
    choice("radio", "repairs", "none", "Don\u2019t save copies", true),
    choice("radio", "repairs", "sure", "Save copies with the repairs that need no asking, such as the document\u2019s title", false),
    choice("radio", "repairs", "all", "Save copies with every suggestion accepted too", false),
  );
  const reports = h("fieldset", {}, h("legend", {}, "Reports to save in the folder"), ...FORMATS.map((k) => choice("checkbox", "formats", k.id, k.words, k.id === "html" || k.id === "csv")));
  const answer = await box(
    "Check a folder",
    [
      h("p", {}, "Access checks every Word, PowerPoint and HTML file in the folder and the folders inside it. You can leave it to work."),
      repairs,
      h("p", { class: "hint" }, "Each copy goes beside its original, which is not changed. A suggestion can be wrong, such as the level of a heading, so look through those copies before you use them."),
      reports,
      h("p", { class: "hint" }, "They go in a new folder named \u201cAccessibility reports\u201d inside the one you choose."),
    ],
    "Choose the folder\u2026",
    "Cancel",
    () => ({ repairs: chosen("repairs")[0], formats: chosen("formats") as Format[] }),
  );
  if (!answer) return;
  const added = await act(api.chooseFolder);
  if (!added) return;
  files = (await act(api.list)) ?? files;
  draw();
  // A file that is in the list already is in the folder all the same: it gets its copy and its place in the reports too.
  const ids = [...added.listed, ...added.added];
  if (ids.length === 0) return say(addedWords(added));
  let all = await checkAll(ids);
  const mine = () => files.filter((f) => ids.includes(f.id));
  const parts: string[] = [];
  let problems = mine().filter((f) => f.state === "failed").map((f) => `${f.name}: ${f.problem ?? ""}`);
  if (all && answer.repairs === "all") {
    all = await each(mine().filter((f) => f.suggested > 0).map((f) => f.id), "Accepting the suggestions", async (id) => {
      const got = await act(() => api.acceptAll(id));
      if (got) put(got.file);
    });
  }
  if (all && answer.repairs !== "none") {
    const made = await saveCopies(mine().filter((f) => !f.upToDate && (answer.repairs === "all" ? f.chosen : f.automatic) > 0).map((f) => f.id));
    parts.push(`${n(made.saved, "repaired copy", "repaired copies")} saved.`);
    const waits = unwritten(mine());
    if (waits) parts.push(`${waits}. Only you can write them.`);
    problems = [...problems, ...made.problems];
    all = made.all;
  }
  if (answer.formats.length > 0 && mine().some((f) => f.state !== "waiting")) {
    say("Writing the reports.");
    const wrote = await act(() => api.folderReports(ids, answer.formats, now()));
    if (wrote) parts.push(`${n(wrote.names.length, "report")} saved in the folder \u201c${wrote.folder}\u201d.`);
    else problems.push(byId("status").textContent ?? "The reports could not be saved.");
  }
  const sum = (k: "errors" | "warnings") => mine().reduce((s, f) => s + f.counts[k], 0);
  const found = `${n(mine().filter((f) => f.state === "checked").length, "file")} checked: ${n(sum("errors"), "error")}, ${n(sum("warnings"), "warning")}. ${parts.join(" ")}`;
  say(`${all ? "The folder is done." : "Stopped before the end."} ${found}`);
  const left = added.leftOut.map((l) => h("li", {}, `${l.what}: ${l.count}`));
  await box(
    all ? "The folder is done" : "The scan was stopped",
    [
      h("p", {}, found),
      left.length ? h("p", {}, "Left out:") : null,
      left.length ? h("ul", {}, ...left) : null,
      problems.length ? h("p", {}, "Problems:") : null,
      problems.length ? h("ul", { class: "scroll scroll--tall", tabindex: "0" }, ...problems.map((p) => h("li", {}, p))) : null,
    ].filter((x) => x !== null),
    "See the files",
    null,
    () => true,
  );
  fileList.focus();
}

// ---- keys, dropping and closing ----

document.addEventListener("keydown", (e) => {
  if (document.querySelector("dialog[open]")) return;
  const key = pressed(onMac, e);
  const keys: Record<string, () => void> = {
    "Control+O": () => void addFiles(),
    "Control+Shift+O": () => void scanFolder(),
    "Control+E": () => void saveReport(),
    "Control+S": () => void saveCopy(),
    F5: () => void checkAgain(),
    F6: () => panel(1),
    "Shift+F6": () => panel(-1),
  };
  const go = keys[key];
  if (!go) return;
  e.preventDefault();
  go();
});

/** F6 goes from panel to panel, as in other Windows programs. */
function panel(by: 1 | -1): void {
  if (!panels.isConnected) return;
  const stops = [() => fileList.focus(), () => (found ? issueList.focus() : issueTitle.focus()), () => (document.getElementById("detail-title") ?? issueTitle).focus()];
  const at = [...panels.children].findIndex((p) => p.contains(document.activeElement));
  stops[(at < 0 ? (by === 1 ? 0 : 2) : at + by + 3) % 3]!();
}

onDrop(
  (over) => (byId("drop-veil").hidden = !over || work !== null),
  (added) => {
    void took(added);
  },
);
onClose(async () => !files.some((f) => f.unsaved) || confirm("Close without saving?", "Some of your answers have not been saved in a repaired copy, and will be lost.", "Close anyway", "Stay here"));

draw();
drawDetail();
