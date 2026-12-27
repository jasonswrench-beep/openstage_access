// SPDX-License-Identifier: Apache-2.0
// A list to choose one thing from, the way every computer's own lists work: Tab goes to the list once, the arrow keys,
// Home, End, Page Up and Page Down move in it, and typing goes to the next one that starts with those letters.

import { h } from "./dom.ts";

export interface Option { id: string; content: Node[]; /** What typing looks for. */ text: string }
export interface Group { title?: string; options: Option[] }

export class Listbox {
  readonly element: HTMLElement;
  private options: HTMLElement[] = [];
  private texts: string[] = [];
  private chosen: string | null = null;
  private typed = "";
  private typedAt = 0;
  private readonly prefix: string;
  private readonly choose: (id: string) => void;

  constructor(prefix: string, labelledBy: string, choose: (id: string) => void) {
    this.prefix = prefix;
    this.choose = choose;
    this.element = h("div", { class: "list", role: "listbox", "aria-labelledby": labelledBy, tabindex: "-1" });
    this.element.addEventListener("click", (e) => {
      const o = e.target instanceof Element ? e.target.closest<HTMLElement>("[role=option]") : null;
      if (o) this.pick(this.options.indexOf(o));
    });
    this.element.addEventListener("keydown", (e) => this.key(e));
  }

  /** Draws the list again. The place it was scrolled to and the focus stay. */
  show(groups: Group[], chosen: string | null): void {
    const had = this.element.contains(document.activeElement);
    const top = this.element.scrollTop;
    this.chosen = chosen;
    this.options = [];
    this.texts = [];
    const draw = (o: Option) => {
      const on = o.id === chosen;
      const el = h("div", { class: "option", role: "option", id: `${this.prefix}-${o.id}`, "aria-selected": String(on), tabindex: "-1" }, ...o.content);
      el.dataset["id"] = o.id;
      this.options.push(el);
      this.texts.push(o.text.toLowerCase());
      return el;
    };
    const parts = groups.filter((g) => g.options.length > 0).map((g, i) => {
      if (!g.title) return h("div", { role: "presentation" }, ...g.options.map(draw));
      const id = `${this.prefix}-group-${i}`;
      return h("div", { role: "group", "aria-labelledby": id }, h("div", { class: "group-title", role: "presentation", id }, g.title), ...g.options.map(draw));
    });
    this.element.replaceChildren(...parts);
    const stop = this.options.find((o) => o.dataset["id"] === chosen) ?? this.options[0];
    if (stop) stop.tabIndex = 0;
    this.element.scrollTop = top;
    if (had) stop?.focus({ preventScroll: true });
  }

  focus(): void {
    this.options.find((o) => o.tabIndex === 0)?.focus();
  }

  /** Brings the chosen one into view inside the list, without moving the focus or the page: where the panels stand under
   *  each other, moving the page would take what the person is on out of sight. */
  reveal(): void {
    const o = this.options.find((x) => x.dataset["id"] === this.chosen);
    if (!o) return;
    const list = this.element.getBoundingClientRect();
    const its = o.getBoundingClientRect();
    if (its.top < list.top) this.element.scrollTop -= list.top - its.top;
    else if (its.bottom > list.bottom) this.element.scrollTop += Math.min(its.bottom - list.bottom, its.top - list.top);
  }

  private pick(i: number): void {
    const o = this.options[i];
    if (!o) return;
    for (const other of this.options) {
      other.tabIndex = other === o ? 0 : -1;
      other.setAttribute("aria-selected", String(other === o));
    }
    this.chosen = o.dataset["id"] ?? null;
    o.focus();
    if (this.chosen !== null) this.choose(this.chosen);
  }

  private key(e: KeyboardEvent): void {
    if (e.ctrlKey || e.altKey || e.metaKey) return;
    const at = this.options.findIndex((o) => o === document.activeElement);
    const last = this.options.length - 1;
    const to: Record<string, number> = { ArrowDown: at + 1, ArrowUp: at - 1, Home: 0, End: last, PageDown: at + 10, PageUp: at - 10, " ": at, Enter: at };
    const next = to[e.key];
    if (next !== undefined && !(e.key === " " && this.typed && Date.now() - this.typedAt < 700)) {
      e.preventDefault();
      this.pick(Math.max(0, Math.min(last, next)));
      return;
    }
    if (e.key.length !== 1) return;
    e.preventDefault();
    this.typed = Date.now() - this.typedAt < 700 ? this.typed + e.key.toLowerCase() : e.key.toLowerCase();
    this.typedAt = Date.now();
    // One letter goes on to the next; more letters stay on one that still fits.
    const from = this.typed.length === 1 ? at + 1 : at;
    for (let k = 0; k <= last; k++) {
      const i = (from + k) % (last + 1);
      if (this.texts[i]?.startsWith(this.typed)) return this.pick(i);
    }
  }
}
