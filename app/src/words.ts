// SPDX-License-Identifier: Apache-2.0
// The window's sentences, apart from the page so they can be tested.

import type { Added, Counts, Decision, FileView, Issue, Made, Offer, Severity } from "./api.ts";

export const n = (count: number, one: string, many = `${one}s`): string => `${count} ${count === 1 ? one : many}`;

/** The keys of a shortcut as a screen reader is told them. On a Mac, Command does what Control does elsewhere, and F5 may belong to the Mac. */
export function keysFor(mac: boolean, keys: string): string {
  return mac ? (keys === "F5" ? "Meta+R F5" : keys.replace("Control", "Meta")) : keys;
}

/** What was pressed, in the names the window's shortcuts have. On a Mac, Control is left alone: it moves the cursor in text there. */
export function pressed(mac: boolean, e: Pick<KeyboardEvent, "key" | "ctrlKey" | "metaKey" | "shiftKey">): string {
  const key = `${(mac ? e.metaKey && !e.ctrlKey : e.ctrlKey || e.metaKey) ? "Control+" : ""}${e.shiftKey ? "Shift+" : ""}${e.key.length === 1 ? e.key.toUpperCase() : e.key}`;
  return mac && key === "Control+R" ? "F5" : key;
}

export const SEVERITY: Record<Severity, { word: string; many: string }> = {
  error: { word: "Error", many: "Errors" },
  warning: { word: "Warning", many: "Warnings" },
  manual: { word: "Manual check", many: "Manual checks" },
};

/** Whether an issue still waits, with a suggestion that can be accepted as it is. */
export const suggested = (i: Issue): boolean => i.offer?.tier === "guided" && i.decision.is === "open" && (i.offer.ask === "nothing" || i.offer.suggestion !== undefined);

/** The issues that are accepted together with this one: those of its kind that wait with a suggestion. None when this one
 *  has no suggestion itself, since what it says of its repair is not what theirs do. */
export const alike = (issues: Issue[], issue: Issue): Issue[] => (suggested(issue) ? issues.filter((i) => i.rule === issue.rule && suggested(i)) : []);

export const KIND: Record<FileView["kind"], string> = { docx: "Word", pptx: "PowerPoint", html: "Web page" };

export function counts(c: Counts): string {
  return `${n(c.errors, "error")}, ${n(c.warnings, "warning")}`;
}

/** A file's line in the list. */
export function fileState(f: FileView): string {
  if (f.state === "waiting") return "Not checked yet";
  if (f.state === "failed") return "Could not be checked";
  const found = f.counts.errors + f.counts.warnings === 0 ? "No errors or warnings" : counts(f.counts);
  return found;
}

/** What stands beside an issue in the list: what will happen to it. */
export function issueState(i: Issue, kind: FileView["kind"]): string {
  if (!i.offer) return "";
  if (i.decision.is === "repair") return i.decision.decorative ? "Will be marked as decorative" : "Will be repaired";
  if (i.decision.is === "leave") return "Left as it is";
  if (i.offer.tier === "by-hand") return `Repair in ${KIND[kind]}`;
  return i.offer.suggestion === undefined && i.offer.ask !== "nothing" ? "Needs your words" : "Needs your OK";
}

/** What the text becomes with this answer: the engine's own words, with the answer in place of its suggestion. */
export function after(o: Offer, answer: string): string {
  if (o.ask === "level") return (o.after ?? "").replace(/^Heading \d+/, `Heading ${answer}`);
  if (o.ask === "points") return `${answer} points`;
  if (o.ask === "text" || o.ask === "description") return answer;
  if (o.ask === "language") return languageName(answer);
  return o.after ?? "";
}

/** The two colours of a contrast issue, from "#AAAAAA on #FFFFFF". */
export function colors(words: string | undefined): { text: string; behind: string } | null {
  const m = /^(#[0-9a-f]{6}) on (#[0-9a-f]{6})$/i.exec(words ?? "");
  return m ? { text: m[1]!, behind: m[2]! } : null;
}

export function contrast(a: string, b: string): number {
  const light = (hex: string) => {
    const [r, g, bl] = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255).map((v) => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4));
    return 0.2126 * r! + 0.7152 * g! + 0.0722 * bl!;
  };
  const [x, y] = [light(a), light(b)];
  return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05);
}

export function languageName(tag: string): string {
  try {
    const name = new Intl.DisplayNames(["en"], { type: "language", languageDisplay: "standard" }).of(tag);
    return name && name !== tag ? `${name}, ${tag}` : tag;
  } catch {
    return tag;
  }
}

/** The languages offered by name; any other can be typed. */
export const LANGUAGES = ["en-US", "en-GB", "en-CA", "ar-SA", "zh-CN", "zh-TW", "fr-FR", "fr-CA", "de-DE", "he-IL", "hi-IN", "it-IT", "ja-JP", "ko-KR", "pl-PL", "pt-BR", "pt-PT", "ru-RU", "es-ES", "es-MX", "es-US"];

/** Whether an issue still waits for a description, a caption or a title that only the person can write. */
export const needsWords = (i: Issue): boolean => i.decision.is === "open" && (i.offer?.ask === "description" || ((i.rule === "table-caption" || i.rule === "slide-title") && i.offer !== undefined && i.offer.suggestion === undefined));

/** What still waits for words that only the person can write, such as "2 pictures still need a description". Empty when nothing does. */
export function unwritten(files: Pick<FileView, "pictures" | "tables" | "slides">[]): string {
  const [pictures, tables, slides] = (["pictures", "tables", "slides"] as const).map((what) => files.reduce((s, f) => s + f[what], 0)) as [number, number, number];
  const need = (count: number) => (count === 1 ? "needs" : "need");
  const parts = [];
  if (pictures > 0) parts.push(`${n(pictures, "picture")} still ${need(pictures)} a description`);
  if (tables > 0) parts.push(`${n(tables, "table")} still ${need(tables)} a caption`);
  if (slides > 0) parts.push(`${n(slides, "slide")} still ${need(slides)} a title`);
  return parts.length > 2 ? `${parts.slice(0, -1).join(", ")}, and ${parts.at(-1)}` : parts.join(", and ");
}

/** What a repair is called on its button. */
export function repairWords(o: Offer): string {
  if (o.ask === "description") return "Save this description";
  if (o.ask === "text") return "Use these words";
  return "Accept this repair";
}

/** Whether two decisions would do the same thing. */
export const settled = (d: Decision): boolean => d.is !== "open";

/** The next issue that waits for an answer, after `from` and then round from the top. */
export function nextOpen(issues: Issue[], from: number): Issue | null {
  const at = issues.findIndex((i) => i.index === from);
  const round = [...issues.slice(at + 1), ...issues.slice(0, Math.max(at, 0))];
  return round.find((i) => i.offer && i.offer.tier !== "by-hand" && !settled(i.decision)) ?? null;
}

/** What was added, and what was left out. */
export function addedWords(a: Added): string {
  const parts = [a.added.length === 0 ? "No new files to check." : `${n(a.added.length, "file")} added.`];
  if (a.already > 0) parts.push(`${n(a.already, "file was", "files were")} already in the list.`);
  if (a.leftOut.length > 0) parts.push(`Left out: ${a.leftOut.map((l) => `${l.what}: ${l.count}`).join("; ")}.`);
  return parts.join(" ");
}

/** The time now, in words and as a stamp with this computer's own time zone. */
export function now(d = new Date()): Made {
  const two = (v: number) => String(Math.trunc(Math.abs(v))).padStart(2, "0");
  const off = -d.getTimezoneOffset();
  const iso = `${d.getFullYear()}-${two(d.getMonth() + 1)}-${two(d.getDate())}T${two(d.getHours())}:${two(d.getMinutes())}:${two(d.getSeconds())}${off < 0 ? "-" : "+"}${two(off / 60)}:${two(off % 60)}`;
  return { words: d.toLocaleString("en-US", { dateStyle: "long", timeStyle: "short" }), iso };
}
