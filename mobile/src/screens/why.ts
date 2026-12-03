import { h, icon, money, signed } from "../ui";
import type { Snapshot } from "../snapshot";

const WHY: Record<string, [string, string]> = {
  one_time: ["star", "One-time buys"], new_places: ["plus", "New places"], bills: ["calendar", "Bills"],
  more_often: ["repeat", "Went more often"], paid_more: ["arrow-up-right", "Paid more each time"], stopped: ["x", "Stopped going"],
};

// Why: the change as a stack of bars you can read with a thumb, each reason opens its shops.
export default function why(s: Snapshot): HTMLElement {
  const w = s.why;
  const change = w.this_total.minor - w.base_total.minor;
  const max = Math.max(...w.reasons.map((r) => Math.abs(r.delta.minor)), 1);
  return h("div", {},
    h("section", { class: "hero compact" },
      h("div", { class: "k" }, `${w.this_label} vs ${w.base_label}`),
      h("div", { class: "huge" }, signed({ ...w.this_total, minor: change })),
      h("div", { class: "sub" }, `${money(w.base_total, true)} → ${money(w.this_total, true)}`)),
    h("div", { class: "group" }, ...w.reasons.map((r) => {
      const [ic, label] = WHY[r.key] ?? ["info", r.key];
      const shops = h("div", { class: "shops", hidden: true }, ...r.shops.map((sh) =>
        h("div", { class: "shop" }, h("span", { class: "grow" }, sh.name, h("div", { class: "small muted" }, sh.visits)), h("b", { class: sh.delta.minor > 0 ? "warn" : "good" }, signed(sh.delta)))));
      const up = r.delta.minor > 0;
      return h("div", {},
        h("button", { class: "list-row", "aria-expanded": "false", onclick: (e: Event) => { shops.hidden = !shops.hidden; (e.currentTarget as HTMLElement).setAttribute("aria-expanded", String(!shops.hidden)); } },
          h("span", { class: "muted" }, icon(ic)),
          h("span", { class: "grow" }, label, h("div", { class: `bar ${up ? "warn" : "good"}` }, h("i", { style: `width:${(Math.abs(r.delta.minor) / max) * 100}%` }))),
          h("b", { class: up ? "warn" : "good" }, signed(r.delta))),
        shops);
    })),
    h("p", { class: "hint" }, icon("info", 14), " Tap a reason to see the shops. Full bank lines are on your PC."));
}
