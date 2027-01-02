// SPDX-License-Identifier: Apache-2.0
// What the window asks of the program (../src-tauri), and the shapes it is told (../../core/src/views.rs). In the
// browser preview the same calls go to dev-server.mjs.

import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";

export type Severity = "error" | "warning" | "manual";
export interface Counts { errors: number; warnings: number; manual: number }
export interface Copy { name: string; done: number; skipped: { title: string; reason: string }[]; counts: Counts }
export interface FileView {
  id: number;
  name: string;
  folder: string;
  kind: "docx" | "pptx" | "html";
  /** An old .doc file, checked as the .docx that Word makes of it. */
  old: boolean;
  state: "waiting" | "checked" | "failed";
  problem?: string;
  counts: Counts;
  noRepair?: string;
  chosen: number;
  open: number;
  /** How many of those have a suggestion that can be accepted as it is. */
  suggested: number;
  /** How many pictures, tables and slides wait for a description, a caption or a title that only the person can write. */
  pictures: number;
  tables: number;
  slides: number;
  byHand: number;
  automatic: number;
  upToDate: boolean;
  unsaved: boolean;
  copy?: Copy;
}
export type Ask = "nothing" | "text" | "description" | "level" | "language" | "color" | "points";
export interface Offer {
  id: string;
  rule: string;
  tier: "automatic" | "guided" | "manual" | "by-hand";
  action: string;
  ask: Ask;
  suggestion?: string;
  before?: string;
  after?: string;
  places: number;
}
export type Decision = { is: "open" } | { is: "leave" } | { is: "repair"; answer?: string; decorative?: boolean };
export interface Criterion { number: string; name: string; level: string }
export interface Issue {
  index: number;
  rule: string;
  title: string;
  severity: Severity;
  message: string;
  fix: string;
  wcag: Criterion[];
  section508?: string;
  where: string;
  words: string;
  count: number;
  offer?: Offer;
  decision: Decision;
}
export interface Manual { rule: string; title: string; message: string; wcag: Criterion[] }
export interface Issues { file: FileView; issues: Issue[]; manual: Manual[]; limits: string[] }
export interface Context {
  lines?: { text: string; heading?: number; here: boolean }[];
  table?: string[][];
  size?: [number, number];
  picture?: { name?: string; kind: string; media?: string; data?: string };
  code?: string;
}
/** `listed` are the files that were in the list already; there are `already` of them. */
export interface Added { added: number[]; already: number; listed: number[]; leftOut: { what: string; count: number }[] }
export type Format = "html" | "pdf" | "csv" | "json";
export interface Made { words: string; iso: string }

const inProgram = "__TAURI_INTERNALS__" in window;

async function ask<T>(command: string, args: Record<string, unknown> = {}): Promise<T> {
  if (inProgram) return invoke<T>(command, args);
  const reply = await fetch(`/call/${command === "access" ? args["name"] : command}`, { method: "POST", body: JSON.stringify(command === "access" ? args["args"] : args) });
  const answer = (await reply.json()) as { ok?: T; error?: string };
  if (answer.error !== undefined) throw answer.error;
  return answer.ok as T;
}
const access = <T>(name: string, args: Record<string, unknown> = {}) => ask<T>("access", { name, args });

export const api = {
  list: () => access<FileView[]>("list"),
  check: (id: number) => access<FileView>("check", { id }),
  issues: (id: number) => access<Issues>("issues", { id }),
  context: (id: number, index: number) => access<Context>("context", { id, index }),
  decide: (id: number, index: number, decision: Decision) => access<{ file: FileView; issue: Issue }>("decide", { id, index, decision }),
  acceptLike: (id: number, index: number) => access<{ file: FileView; issue: Issue; accepted: number }>("accept_like", { id, index }),
  acceptAll: (id: number) => access<{ file: FileView; accepted: number }>("accept_all", { id }),
  save: (id: number) => access<FileView>("save", { id }),
  openCopy: (id: number) => access<{ id: number }>("open_copy", { id }),
  remove: (id: number) => access<null>("remove", { id }),
  clear: () => access<null>("clear"),
  folderReports: (ids: number[], formats: Format[], made: Made) => access<{ folder: string; names: string[] }>("folder_reports", { ids, formats, made }),
  chooseFiles: () => ask<Added | null>("choose_files"),
  chooseFolder: () => ask<Added | null>("choose_folder"),
  saveReport: (ids: number[] | null, format: Format, made: Made) => ask<string | null>("save_report", { ids, format, made }),
  saveIn: (id: number) => ask<FileView | null>("save_in", { id }),
  openFile: (id: number, copy: boolean) => ask<null>("open_file", { id, copy }),
  showFile: (id: number, copy: boolean) => ask<null>("show_file", { id, copy }),
};

/** Files dropped on the window, which only the program itself can take. */
export function onDrop(over: (dragging: boolean) => void, dropped: (added: Added) => void): void {
  if (!inProgram) return;
  void listen<boolean>("drag", (e) => over(e.payload));
  void listen<Added>("dropped", (e) => dropped(e.payload));
}

/** Asks `mayClose` when the person closes the window; the window stays when it says no. */
export function onClose(mayClose: () => boolean | Promise<boolean>): void {
  if (!inProgram) return;
  void getCurrentWindow().onCloseRequested(async (e) => {
    if (!(await mayClose())) e.preventDefault();
  });
}

/** What went wrong, in words. The program answers with a sentence; anything else is a fault of ours. */
export function wrong(e: unknown): string {
  return typeof e === "string" ? e : `Something went wrong inside Access: ${e instanceof Error ? e.message : String(e)}`;
}
