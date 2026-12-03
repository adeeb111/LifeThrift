// Groceries by item, from receipts.
import { call, exec } from "../api";
import { busy, card, empty, field, h, icon, modal, money, pct, spark, toast } from "../ui";
import { badge, donut, monthBars, short, treemap } from "../charts";
import { go } from "../main";

let months = 3;

export default async function groceries(root: HTMLElement) {
  const redo = () => { root.replaceChildren(); groceries(root); };
  const seg = h("div", { class: "seg-ctl", role: "group", "aria-label": "Period" },
    ...[1, 3, 6, 12].map((m) => h("button", { class: m === months ? "on" : "", onclick: () => { months = m; redo(); } }, m === 1 ? "This month" : `${m} months`)));
  root.append(h("header", { class: "page" }, h("h1", {}, "Groceries"), h("div", { class: "spacer" }), seg,
    h("button", { class: "btn primary", onclick: () => go("capture") }, icon("receipt"), "Add receipt")), busy());
  const s = await call("settings_get");
  const d = await call("grocery_dashboard", { months, currency: s.currency });
  root.lastElementChild!.remove();
  if (!d.items.length) {
    root.append(card("No groceries yet", "cart", empty("Snap or import a grocery receipt; every item shows up here")));
    return;
  }

  const shelves: string[] = d.shelves.map((x: any) => x[0]);
  const top = h("div", { class: "grid g3" },
    card("Spent", "cart", h("div", { class: "stat" }, money(d.total, { whole: true })), h("div", { class: "small muted" }, `${d.receipts} receipts`)),
    card("Average shop", "receipt", h("div", { class: "stat" }, money(d.average_basket, { whole: true }))),
    card("Items tracked", "list", h("div", { class: "stat" }, String(d.items.length))));

  const map = card("What you spend on", "chart",
    treemap(d.items.slice(0, 30).map((i: any) => ({ label: i.name, value: i.total.minor, group: shelves.indexOf(i.shelf), groups: shelves.length, sub: money(i.total, { whole: true }) }))),
    h("div", { class: "small muted" }, "Bigger box = more money. Darker = bigger shelf."));

  const shelfCard = card("By shelf", "list",
    h("div", { class: "split" },
      donut(d.shelves.map((x: any) => ({ label: x[0], value: x[1].minor })), short(d.total.minor), "groceries"),
      h("div", {}, ...d.shelves.map((x: any, i: number) => h("div", { class: "row" },
        h("i", { style: `display:inline-block;width:10px;height:10px;border-radius:3px;background:var(--accent);opacity:${(1 - (i / Math.max(1, shelves.length - 1)) * 0.75).toFixed(2)}` }),
        h("span", { class: "grow" }, x[0]), h("span", { class: "amt" }, money(x[1], { whole: true })))))));

  const items = card("Items", "cart",
    h("table", {}, h("thead", {}, h("tr", {}, h("th", {}, "Item"), h("th", {}, "Shelf"), h("th", { class: "r" }, "Bought"), h("th", {}, "Price"), h("th", { class: "r" }, "Change"), h("th", { class: "r" }, "Total"))),
      h("tbody", {}, ...d.items.slice(0, 25).map((i: any) => h("tr", {},
        h("td", {}, h("b", {}, i.name), h("button", { class: "btn icon ghost", title: "Rename", "aria-label": `Rename ${i.name}`, onclick: () => renameItem(i, redo) }, icon("edit")),
          i.cheapest_store ? h("div", { class: "small muted" }, `cheapest at ${i.cheapest_store}`) : null),
        h("td", {}, h("span", { class: "tag" }, i.shelf)),
        h("td", { class: "r" }, `${i.times}×`),
        h("td", {}, h("div", { style: "display:flex;gap:8px;align-items:center" }, spark(i.prices), h("span", { class: "small" }, `${money(i.unit_price)}${i.unit !== "item" ? "/" + i.unit : ""}`))),
        h("td", { class: "r" }, i.times > 1 ? pct(i.change_bp) : h("span", { class: "muted" }, "—")),
        h("td", { class: "r" }, h("span", { class: "amt" }, money(i.total))))))));

  const movers = card("Price changes", "trending-up",
    ...(d.price_up.length || d.price_down.length
      ? [
          ...d.price_up.map((m: any) => h("div", { class: "row" }, icon("arrowUp"), h("span", { class: "grow" }, m[0]), pct(m[1]))),
          ...d.price_down.map((m: any) => h("div", { class: "row" }, icon("arrowDown"), h("span", { class: "grow" }, m[0]), pct(m[1]))),
        ]
      : [empty("Needs the same item on 2+ receipts")]));

  const maxS = Math.max(...d.stores.map((x: any) => x.total.minor), 1);
  const stores = card("Stores", "house",
    ...d.stores.map((x: any) => h("div", { class: "row" }, badge(x.store), h("span", { style: "width:130px" }, x.store, h("div", { class: "small muted" }, `${x.visits} visits · avg ${money(x.average_basket, { whole: true })}`)),
      h("div", { class: "grow" }, h("div", { class: "bar" }, h("i", { style: `width:${(x.total.minor / maxS) * 100}%` }))), h("span", { class: "amt" }, money(x.total, { whole: true })))));

  const trend = card("Grocery spend by month", "chart",
    monthBars(d.months.map((m: any) => ({ label: new Date(m[0] + "-15").toLocaleDateString("en-CA", { month: "short" }), value: m[1].minor }))));

  root.append(h("div", { class: "grid", style: "gap:14px" }, top, h("div", { class: "grid g2" }, map, shelfCard), items, h("div", { class: "grid g3" }, movers, stores, trend)));
}

async function renameItem(i: any, done: () => void) {
  const to = h("input", { value: i.product });
  await modal("Rename item", h("div", { class: "grid", style: "gap:10px" }, field("Name", to), h("div", { class: "small muted" }, "Past and future receipts. Use the same name to merge two items.")),
    [{ label: "Save", primary: true, run: async () => {
      if (!to.value.trim()) { toast("Name it", true); return false; }
      await exec("household", { cmd: "rename_item", from: i.product, to: to.value });
      done();
    } }]);
}
