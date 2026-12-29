// SPDX-License-Identifier: Apache-2.0
// The right-hand panel: what the chosen issue is about, what a repair would make of it, and the person's answer.

import type { Context, Criterion, Decision, FileView, Issue, Manual } from "./api.ts";
import { button, h } from "./dom.ts";
import { icon } from "./icons.ts";
import { after, colors, contrast, KIND, LANGUAGES, languageName, repairWords, SEVERITY } from "./words.ts";

export interface Actions {
  decide(decision: Decision): Promise<string | null>;
  acceptLike(): void;
  open(copy: boolean): void;
  step(by: 1 | -1): void;
}

function standards(rule: string, wcag: Criterion[], section508?: string): HTMLElement {
  const list = h("dl", { class: "facts" });
  const add = (term: string, ...words: string[]) => list.append(h("dt", {}, term), ...words.map((w) => h("dd", {}, w)));
  if (wcag.length > 0) add("WCAG 2.1", ...wcag.map((c) => `${c.number} ${c.name} (Level ${c.level})`));
  else add("WCAG 2.1", "Good practice; no criterion asks for it");
  if (section508) add("Section 508", section508);
  add("Rule", rule);
  return h("section", { class: "part", "aria-labelledby": "standards-title" }, h("h3", { id: "standards-title" }, "Standards"), list);
}

export function manualDetail(m: Manual): Node[] {
  return [
    h("p", { class: "badge badge--manual" }, icon("manual"), SEVERITY.manual.word),
    h("h2", { id: "detail-title", tabindex: "-1" }, m.title),
    h("p", { class: "lead" }, m.message),
    h("p", { class: "muted" }, "Only a person can judge this, so Access lists it for every file it fits. It goes in the report as a check to do."),
    standards(m.rule, m.wcag),
  ];
}

/** What the issue is about: the picture, the table, the tag, or the words around it. */
export function contextPart(c: Context, issue: Issue, kind: FileView["kind"]): HTMLElement | null {
  const inside: Node[] = [];
  if (c.picture) {
    const p = c.picture;
    const name = p.name ? ` (${p.name})` : "";
    if (p.data) {
      // The person looking after this file may not see the picture either, so what is known of it is said.
      inside.push(h("figure", { class: "picture" }, h("img", { src: p.data, alt: `The picture this issue is about${name}. It has no useful description yet.` }), h("figcaption", {}, p.name ?? "")));
    } else {
      const what = p.kind === "picture" ? "This picture can't be shown here" : `This is a ${p.kind}, which can't be shown here`;
      inside.push(h("p", { class: "no-picture" }, `${what}${name}. Open the file to see it.`));
    }
  }
  if (c.table?.length) {
    const [rows, columns] = c.size ?? [c.table.length, 0];
    const wide = Math.max(...c.table.map((r) => r.length));
    const body = c.table.map((r) => h("tr", {}, ...r.map((cell) => h("td", {}, cell || "\u00a0"))));
    const more = rows > c.table.length || columns > wide ? `, the first ${c.table.length} rows` : "";
    inside.push(h("div", { class: "scroll", tabindex: "0", role: "region", "aria-label": "The table" }, h("table", {}, h("caption", {}, `The table in your file: ${rows} rows and ${columns} columns${more}`), h("tbody", {}, ...body))));
  }
  if (c.code) inside.push(h("p", {}, h("code", {}, c.code)));
  const lines = c.lines ?? [];
  if (lines.some((l) => l.text)) {
    const line = (l: (typeof lines)[number]) => {
      const words = l.text || (l.here ? (c.picture ? "(the picture is here)" : "(an empty line)") : "");
      if (!words) return null;
      return h("li", { class: l.here ? "line line--here" : "line" }, l.here ? h("span", { class: "here" }, "Here") : null, l.heading ? h("span", { class: "level" }, kind !== "pptx" && (issue.offer || l.heading > 1) ? `Heading ${l.heading}` : "Title") : null, h("span", { class: "line-words" }, words));
    };
    inside.push(h("ul", { class: "lines", role: "list" }, ...lines.map(line)));
  }
  if (inside.length === 0) return null;
  return h("section", { class: "part", "aria-labelledby": "context-title" }, h("h3", { id: "context-title" }, "In your file"), ...inside);
}

/** The field for an answer, and how to read it. */
function field(issue: Issue, kind: FileView["kind"], start: string, changed: () => void): { nodes: Node[]; read: () => string } {
  const o = issue.offer!;
  const whole = kind === "pptx" ? "presentation" : "document";
  const label = (words: string, control: HTMLElement, hint?: string) => {
    control.id = "answer";
    if (hint) control.setAttribute("aria-describedby", "answer-hint");
    control.addEventListener("input", changed);
    return [h("label", { for: "answer" }, words), hint ? h("p", { class: "hint", id: "answer-hint" }, hint) : null, control].filter((x) => x !== null);
  };
  if (o.ask === "description") {
    const t = h("textarea", { rows: "3" });
    t.value = start;
    return { nodes: label("Describe the picture", t, "Say what a reader needs to know from it, in a sentence or two. Leave out \u201cpicture of\u201d."), read: () => t.value };
  }
  if (o.ask === "level") {
    const s = h("select", {}, ...[1, 2, 3, 4, 5, 6].map((l) => h("option", { value: String(l), selected: String(l) === start }, `Heading ${l}`)));
    return { nodes: label("Heading level", s), read: () => s.value };
  }
  if (o.ask === "language") {
    const tags = LANGUAGES.includes(start) || !start ? LANGUAGES : [start, ...LANGUAGES];
    const known = [...tags].sort((a, b) => languageName(a).localeCompare(languageName(b)));
    const s = h("select", {}, start ? null : h("option", { value: "" }, "Choose a language"), ...known.map((t) => h("option", { value: t, selected: t === start }, languageName(t))), h("option", { value: "other" }, "Another language"));
    const other = h("input", { type: "text", id: "answer-other", class: "text", size: "10", autocomplete: "off", spellcheck: "false" });
    const more = h("div", { class: "field", hidden: true }, h("label", { for: "answer-other" }, "Its language tag, such as nl-NL"), other);
    s.addEventListener("input", () => (more.hidden = s.value !== "other"));
    other.addEventListener("input", changed);
    return { nodes: [...label(`Language of the ${whole}`, s), more], read: () => (s.value === "other" ? other.value : s.value) };
  }
  if (o.ask === "color") {
    const t = h("input", { type: "text", class: "text", size: "10", autocomplete: "off", spellcheck: "false" });
    t.value = start;
    return { nodes: label("New text colour", t, "Written as # and six letters or digits, such as #1A4F8B."), read: () => t.value };
  }
  const t = h("input", { type: o.ask === "points" ? "number" : "text", class: "text", min: o.ask === "points" ? "9" : undefined, max: o.ask === "points" ? "96" : undefined, step: o.ask === "points" ? "0.5" : undefined, autocomplete: "off" });
  t.value = start;
  const words: Record<string, string> = { "page-title": `Title of the ${whole}`, "slide-title": "Title of the slide", "slide-title-same": "Title of the slide", "table-caption": "Title of the table", "control-name": "Name of the form field" };
  return { nodes: label(o.ask === "points" ? "Size in points" : words[issue.rule] ?? "New words for the link", t), read: () => t.value };
}

function sample(words: string, pair: { text: string; behind: string }): HTMLElement {
  const s = h("span", { class: "sample" }, "Sample text");
  // Set by script, one property at a time, which the page's content policy allows; a style attribute is not.
  s.style.color = pair.text;
  s.style.backgroundColor = pair.behind;
  return h("span", {}, s, ` ${words}, ${contrast(pair.text, pair.behind).toFixed(1)} to 1`);
}

function repairPart(issue: Issue, file: FileView, alike: number, act: Actions): HTMLElement {
  const o = issue.offer!;
  const title = h("h3", { id: "repair-title" }, "Repair");
  const part = h("section", { class: "part", "aria-labelledby": "repair-title" }, title);
  if (o.tier === "by-hand") {
    part.append(h("p", {}, `Access can't make this repair, so it is one to do in ${KIND[file.kind]}.`), h("p", {}, h("strong", {}, "What to do: "), o.action || issue.fix), h("div", { class: "row" }, button(`Open the file in ${KIND[file.kind]}`, () => act.open(false), { icon: "file" })));
    part.append(h("p", { class: "muted" }, "To keep the repairs Access makes, save the repaired copy first and do this one in the copy."));
    return part;
  }
  const d = issue.decision;
  const start = (d.is === "repair" ? d.answer : undefined) ?? o.suggestion ?? "";
  const problem = h("p", { class: "problem", role: "alert" });
  const afterBox = h("dd", {});
  const f = o.ask === "nothing" ? null : field(issue, file.kind, start, () => show());
  const decorative = o.ask === "description" ? h("input", { type: "checkbox", id: "decorative" }) : null;
  const pair = o.ask === "color" ? colors(o.before) : null;
  const show = () => {
    const answer = f?.read().trim() ?? "";
    if (decorative?.checked) afterBox.replaceChildren("Marked as decorative. A screen reader passes over it.");
    else if (pair && /^#[0-9a-f]{6}$/i.test(answer)) afterBox.replaceChildren(sample(answer, { text: answer, behind: pair.behind }));
    else afterBox.replaceChildren(after(o, answer) || (f ? "Type your words below." : o.action));
  };
  part.append(h("p", {}, o.action));
  const beforeWords = pair ? sample(pair.text, pair) : o.before || (o.ask === "description" ? "No description" : o.ask === "text" && (issue.rule === "page-title" || issue.rule === "slide-title") ? "No title" : o.ask === "language" ? "No language set" : "");
  // A repair with nothing to compare, such as taking out empty lines, is already said above.
  const says = beforeWords !== "" || o.ask !== "nothing" || (o.after !== undefined && o.after !== o.action);
  const same = h("dl", { class: "change" });
  if (beforeWords) same.append(h("div", { class: "before" }, h("dt", {}, "Now"), h("dd", {}, beforeWords)));
  same.append(h("div", { class: "after" }, h("dt", {}, "After the repair"), afterBox));
  if (says) part.append(same);
  if (decorative) {
    decorative.checked = d.is === "repair" && d.decorative === true;
    decorative.addEventListener("input", () => {
      document.querySelector<HTMLTextAreaElement>("#answer")!.disabled = decorative.checked;
      show();
    });
  }
  if (f) part.append(h("div", { class: "field" }, ...f.nodes));
  if (decorative) {
    part.append(h("div", { class: "check" }, decorative, h("label", { for: "decorative" }, "This picture is only decoration and needs no description")));
    if (decorative.checked) part.querySelector<HTMLTextAreaElement>("#answer")!.disabled = true;
  }
  show();
  const press = async (decision: Decision) => {
    problem.textContent = "";
    problem.textContent = (await act.decide(decision)) ?? "";
  };
  const repair = () => {
    if (decorative?.checked) return press({ is: "repair", decorative: true });
    const answer = f?.read().trim() ?? "";
    if (f && !answer) {
      problem.textContent = o.ask === "description" ? "Type a description first, or tick that the picture is only decoration." : "Type an answer first.";
      document.getElementById("answer")?.focus();
      return Promise.resolve();
    }
    return press(f && answer !== o.suggestion ? { is: "repair", answer } : { is: "repair" });
  };
  const row = h("div", { class: "row" });
  if (d.is === "repair") {
    part.append(h("p", { class: "decided" }, icon("ok"), o.tier === "automatic" ? "Access makes this repair by itself, in the repaired copy." : "This will be repaired in the repaired copy."));
    if (f) row.append(button("Change the answer", () => void repair(), { primary: true }));
    row.append(button("Leave it as it is", () => void press({ is: "leave" })));
  } else {
    if (d.is === "leave") part.append(h("p", { class: "decided" }, icon("ok"), "You chose to leave this as it is."));
    row.append(button(repairWords(o), () => void repair(), { primary: true }));
    if (d.is === "open") row.append(button("Leave it as it is", () => void press({ is: "leave" })));
    if (alike > 1 && d.is === "open") row.append(button(`Accept all ${alike} like this`, () => act.acceptLike()));
  }
  // The enter key in a one-line field does what the first button does.
  part.addEventListener("keydown", (e) => {
    if (e.key === "Enter" && e.target instanceof HTMLInputElement && e.target.type !== "checkbox") {
      e.preventDefault();
      void repair();
    }
  });
  part.append(problem, row);
  if (o.places > 1) part.insertBefore(h("p", { class: "muted" }, `This changes ${o.places} places.`), same);
  if (!file.upToDate && file.copy && d.is !== "open") part.append(h("p", { class: "muted" }, "The copy you saved does not have your latest answers. Save it again when you are ready."));
  return part;
}

/** `alike` is how many open issues of this rule can be accepted together. */
export function issueDetail(issue: Issue, file: FileView, context: Context | null, alike: number, act: Actions): Node[] {
  const more = issue.count > 1 ? `, and ${issue.count - 1} more like it` : "";
  const out: Node[] = [
    h("p", { class: `badge badge--${issue.severity}` }, icon(issue.severity), SEVERITY[issue.severity].word),
    h("h2", { id: "detail-title", tabindex: "-1" }, issue.title),
    h("p", { class: "lead" }, issue.message),
    h("p", { class: "muted" }, `${issue.where}${more}`),
  ];
  const seen = context ? contextPart(context, issue, file.kind) : null;
  if (seen) out.push(seen);
  if (issue.offer) out.push(repairPart(issue, file, alike, act));
  else {
    out.push(
      h("section", { class: "part", "aria-labelledby": "repair-title" }, h("h3", { id: "repair-title" }, "What to do"), h("p", {}, issue.fix), file.noRepair ? h("p", { class: "muted" }, file.noRepair) : null, h("div", { class: "row" }, button("Open the file", () => act.open(false), { icon: "file" }))),
    );
  }
  out.push(standards(issue.rule, issue.wcag, issue.section508));
  out.push(h("div", { class: "row row--ends" }, button("Previous issue", () => act.step(-1)), button("Next issue", () => act.step(1))));
  return out;
}
