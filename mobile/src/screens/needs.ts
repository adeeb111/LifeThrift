import { h, icon } from "../ui";
import type { Snapshot } from "../snapshot";

export default function needs(s: Snapshot): HTMLElement {
  if (!s.needs.length) return h("div", { class: "empty" }, icon("check-circle", 40), h("p", {}, "Nothing needs you"));
  return h("div", {},
    h("div", { class: "group" }, ...s.needs.map((n) => h("div", { class: "list-row" },
      h("span", { class: n.warn ? "warn" : "muted" }, icon(n.icon)), h("span", { class: "grow" }, n.text), n.detail ? h("span", { class: `small ${n.warn ? "warn" : "muted"}` }, n.detail) : null))),
    h("p", { class: "hint" }, icon("monitor", 14), " Fix these on your PC; the phone shows them so nothing slips."));
}
