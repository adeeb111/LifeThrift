import { h, icon, money } from "../ui";
import type { Snapshot } from "../snapshot";

// Spending: the month's total, then categories as bars; tap one for its shops.
export default function spending(s: Snapshot): HTMLElement {
  const sp = s.spending;
  const max = Math.max(...sp.categories.map((c) => c.spent.minor), 1);
  return h("div", {},
    h("section", { class: "hero compact" }, h("div", { class: "k" }, sp.label), h("div", { class: "huge" }, money(sp.total, true))),
    h("div", { class: "group" }, ...sp.categories.map((c) => {
      const shops = h("div", { class: "shops", hidden: true }, ...c.shops.map((sh) => h("div", { class: "shop" }, h("span", { class: "grow" }, sh.name), h("span", {}, money(sh.spent)))));
      return h("div", {},
        h("button", { class: "list-row", onclick: () => { shops.hidden = !shops.hidden; } },
          h("span", { class: "grow" }, c.name, h("div", { class: "bar" }, h("i", { style: `width:${(c.spent.minor / max) * 100}%` }))),
          h("b", {}, money(c.spent, true)), icon("chevron-down", 16)),
        shops);
    })),
    h("h2", {}, "Latest"),
    h("div", { class: "group" }, ...s.recent.map((r) => h("div", { class: "list-row" },
      h("span", { class: "grow" }, r.name, h("div", { class: "small muted" }, `${r.category ?? ""} · ${new Date(r.date + "T12:00").toLocaleDateString("en-CA", { month: "short", day: "numeric" })}`)),
      h("b", { class: r.amount.minor > 0 ? "good" : "" }, `${r.amount.minor > 0 ? "+" : ""}${money(r.amount)}`)))));
}
