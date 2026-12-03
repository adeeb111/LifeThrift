// Spending dashboard built from bank and card statements.
import { call, exec } from "../api";
import { bar, busy, card, empty, field, h, icon, modal, money, shortDate, toast } from "../ui";
import { badge, donut, monthBars, short, weekStrip } from "../charts";
import { go } from "../main";
import { foundCard, personCard } from "../review";

let months = 3;

export default async function spending(root: HTMLElement) {
  const redo = () => { root.replaceChildren(); spending(root); };
  const seg = h("div", { class: "seg-ctl", role: "group", "aria-label": "Period" },
    ...[1, 3, 6, 12].map((m) => h("button", { class: m === months ? "on" : "", onclick: () => { months = m; redo(); } }, m === 1 ? "This month" : `${m} months`)));
  root.append(h("header", { class: "page" }, h("h1", {}, "Spending"), h("div", { class: "spacer" }), seg), busy());
  const s = await call("settings_get");
  const d = await call("spending_dashboard", { months, currency: s.currency });
  root.lastElementChild!.remove();
  if (!d.merchants.length) {
    root.append(card("No spending yet", "bank", empty("Import a bank or card statement to build this"), h("button", { class: "btn primary", onclick: () => go("capture") }, icon("upload"), "Import")));
    return;
  }

  // The ring's middle is everything spent, not just the top shops.
  const spentTotal = (d.categories ?? []).reduce((a: number, c: any) => a + Math.max(0, c.spent?.minor ?? 0), 0) || d.merchants.reduce((a: number, m: any) => a + m.total.minor, 0);
  const avgMonth = d.months.filter((m: any) => m.spend.minor > 0);
  const avg = avgMonth.length ? avgMonth.reduce((a: number, m: any) => a + m.spend.minor, 0) / avgMonth.length : 0;

  // 12 months of spending, income as a tick
  const trend = card("12 months", "chart",
    monthBars(d.months.map((m: any) => ({ label: new Date(m.month + "-15").toLocaleDateString("en-CA", { month: "short" }), value: m.spend.minor, mark: m.income.minor }))),
    h("div", { class: "legend" }, h("span", {}, h("i", { class: "sw" }), "spent"), h("span", {}, h("i", { style: "background:var(--text);opacity:.55" }), "money in"), h("span", {}, `avg ${short(avg)}/month`)));

  // subscriptions
  const subs = d.subscriptions;
  const subCard = card("Subscriptions & bills", "calendar",
    h("div", { style: "display:flex;gap:18px;align-items:baseline;margin-bottom:6px" },
      h("div", {}, h("div", { class: "stat" }, money(subs.monthly_total, { whole: true })), h("div", { class: "small muted" }, "a month")),
      h("div", {}, h("div", { class: "stat", style: "font-size:18px" }, money(subs.yearly_total, { whole: true })), h("div", { class: "small muted" }, "a year")),
      subs.went_up ? h("span", { class: "tag warn" }, `${subs.went_up} went up`) : null),
    ...subs.items.slice(0, 8).map((x: any) => h("div", { class: "row" }, badge(x.name), h("span", { class: "grow" }, x.name, h("div", { class: "small muted" }, `next ${shortDate(x.next_expected)}`)),
      x.change_minor > 0 ? h("span", { class: "tag warn" }, `+${money({ minor: x.change_minor, currency: x.amount.currency })}`) : null,
      h("div", { style: "text-align:right" }, h("div", { class: "amt" }, money(x.monthly)), h("div", { class: "small muted" }, `${money(x.yearly, { whole: true })}/yr`)))));

  // top companies
  const maxM = Math.max(...d.merchants.map((m: any) => m.total.minor));
  const companies = card("Where your money goes", "bank",
    ...d.merchants.slice(0, 12).map((m: any) => h("div", { class: "row" }, badge(m.name),
      h("div", { style: "width:170px;min-width:0" }, h("div", { class: "grow", style: "white-space:nowrap;overflow:hidden;text-overflow:ellipsis" }, m.name), h("div", { class: "small muted" }, `${m.count}× · ${m.category ?? "no category"}`)),
      h("div", { class: "grow" }, bar((m.total.minor / maxM) * 100)),
      m.subscription ? h("span", { class: "tag" }, "repeats") : null,
      h("button", { class: "btn icon ghost", title: "Rename or set category", "aria-label": `Rename ${m.name}`, onclick: () => renameMerchant(m, redo) }, icon("edit")),
      h("div", { style: "width:92px;text-align:right" }, h("div", { class: "amt" }, money(m.total, { whole: true })), h("div", { class: "small muted" }, `${(m.share_bp / 100).toFixed(1)}%`)))));

  // categories donut
  const cats = d.categories.filter((c: any) => c.spent.minor > 0).slice(0, 7);
  const catCard = card("By category", "list",
    h("div", { class: "split" },
      donut(cats.map((c: any) => ({ label: c.name, value: c.spent.minor })), short(spentTotal), months === 1 ? "this month" : `${months} months`),
      h("div", {}, ...cats.map((c: any, i: number) => h("div", { class: "row" },
        h("i", { style: `display:inline-block;width:10px;height:10px;border-radius:3px;background:var(--accent);opacity:${(1 - (i / Math.max(1, cats.length - 1)) * 0.75).toFixed(2)}` }),
        h("span", { class: "grow" }, c.name), h("span", { class: "amt" }, money(c.spent, { whole: true })))))));

  const week = card("By day of week", "calendar", weekStrip(d.weekday), h("div", { class: "small muted" }, "Average per weekday"));

  const income = card("Money in", "arrowDown",
    ...(d.income.length
      ? d.income.map((i: any) => h("div", { class: "row" }, badge(i.payee), h("span", { class: "grow" }, i.payee, h("div", { class: "small muted" }, `every ~${i.cadence_days} days · next ${shortDate(i.next_expected)}`)), h("span", { class: "amt in" }, money(i.typical))))
      : [empty("No regular income found yet")]));

  const [people, found] = await Promise.all([personCard(), foundCard().catch(() => null)]);
  root.append(h("div", { class: "grid", style: "gap:14px" }, found, trend, h("div", { class: "grid g2" }, companies, h("div", { class: "grid", style: "gap:14px" }, subCard, income)), h("div", { class: "grid g2" }, catCard, week), people));
}

async function renameMerchant(m: any, done: () => void) {
  const cats: any[] = await call("categories");
  const name = h("input", { value: m.name });
  const pattern = h("input", { value: m.pattern });
  const cat = h("select", {}, h("option", { value: "" }, "Keep as is"), ...cats.filter((c) => c.kind === "expense").map((c) => h("option", { value: c.id, selected: c.name === m.category }, c.name)));
  await modal("Rename merchant", h("div", { class: "grid", style: "gap:10px" }, field("Name", name), field("Category", cat), field("Statement text to match", pattern),
    h("div", { class: "small muted" }, "Applies to past and future lines that contain this text.")),
    [{ label: "Save", primary: true, run: async () => {
      if (pattern.value.trim().length < 3) { toast("Statement text needs 3+ letters", true); return false; }
      const out = await exec("money", { cmd: "set_merchant_alias", id: crypto.randomUUID(), pattern: pattern.value, name: name.value, category_id: cat.value || null });
      if (out.inserted) toast(`${out.inserted} past lines categorized`);
      done();
    } }]);
}
