// SPDX-License-Identifier: Apache-2.0
// Small helpers for making elements and boxes.

import { icon, type IconName } from "./icons.ts";
import { keysFor } from "./words.ts";

export const onMac = navigator.platform.startsWith("Mac");

export type Child = Node | string | null | undefined | false;

export function h<K extends keyof HTMLElementTagNameMap>(tag: K, props: Record<string, string | boolean | undefined> = {}, ...children: Child[]): HTMLElementTagNameMap[K] {
  const el = document.createElement(tag);
  for (const [k, v] of Object.entries(props)) {
    if (v === false || v === undefined) continue;
    if (k === "class") el.className = String(v);
    else el.setAttribute(k, v === true ? "" : v);
  }
  for (const c of children) if (c !== null && c !== undefined && c !== false) el.append(c);
  return el;
}

export interface ButtonLook { icon?: IconName; primary?: boolean; keys?: string; class?: string; describedBy?: string }

export function button(words: string, press: () => void, look: ButtonLook = {}): HTMLButtonElement {
  const b = h("button", { type: "button", class: look.class ?? (look.primary ? "button button--primary" : "button"), "aria-keyshortcuts": look.keys && keysFor(onMac, look.keys), "aria-describedby": look.describedBy }, look.icon ? icon(look.icon) : null, words);
  b.addEventListener("click", press);
  return b;
}

/**
 * A modal box: its heading names it, Escape and the cancel button close it, and focus goes back where it was. `yes`
 * gives the answer, or a message when something in the box has to be put right first.
 */
export function box<T>(title: string, body: Node[], yes: string, no: string | null, answer: () => T | { wrong: string }, safeFirst = false): Promise<T | null> {
  return new Promise((resolve) => {
    const before = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    const problem = h("p", { class: "problem", role: "alert" });
    const done = (a: T | null) => {
      dialog.close();
      dialog.remove();
      if (before?.isConnected) before.focus();
      resolve(a);
    };
    const no_ = no === null ? null : button(no, () => done(null));
    const yes_ = h("button", { type: "submit", class: "button button--primary" }, yes);
    const words = h("div", { id: "box-words" }, ...body);
    const field = words.querySelector<HTMLElement>("input, select, textarea");
    const form = h("form", { method: "dialog" }, h("h2", { id: "box-title" }, title), words, problem, h("div", { class: "row row--end" }, no_, yes_));
    const dialog = h("dialog", { class: "box", "aria-labelledby": "box-title" }, form);
    // With nothing to fill in, the focus starts on a button, so the words are read out with the title.
    if (!field) dialog.setAttribute("aria-describedby", "box-words");
    form.addEventListener("submit", (e) => {
      e.preventDefault();
      const a = answer();
      if (typeof a === "object" && a !== null && "wrong" in a) problem.textContent = a.wrong;
      else done(a as T);
    });
    dialog.addEventListener("cancel", (e) => {
      e.preventDefault();
      done(null);
    });
    document.body.append(dialog);
    dialog.showModal();
    (field ?? (safeFirst && no_ ? no_ : yes_)).focus();
  });
}

/** Asks a yes or no question; focus starts on the safe answer. */
export async function confirm(question: string, detail: string, yes: string, no: string): Promise<boolean> {
  return (await box(question, [h("p", {}, detail)], yes, no, () => true, true)) === true;
}
