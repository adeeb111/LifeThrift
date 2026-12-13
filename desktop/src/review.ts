// Two cards that make the monthly upload worth it: what LifeThrift found in your
// money this month, and which months each account is missing.
import { call } from "./api";
import { card, empty, h, icon, money, shortDate } from "./ui";
import { steps } from "./charts";
import { showSource } from "./source";
import { go } from "./main";

const FOUND: Record<string, [string, string]> = {
  duplicate: ["copy", "Charged twice"],
  price_up: ["arrowUp", "Went up"],
  fee: ["bank", "Fees"],
  new_repeating: ["calendar", "New repeating charge"],
  after_cancel: ["x", "Charged after you cancelled"],
};

export async function foundCard(): Promise<HTMLElement> {
  const f = await call("money_found");
  if (!f.items.length) return card("Money found", "gift", empty("Nothing odd this month. Duplicates, price rises and fees show up here."));
  const max = Math.max(...f.items.map((i: any) => i.amount.minor), 1);
  const counted = f.items.filter((i: any) => i.kind !== "new_repeating");
  const fresh = f.items.filter((i: any) => i.kind === "new_repeating");
  return card("Money found", "gift",
    h("div", { class: "found-head" },
      h("div", {}, h("div", { class: "big" }, money(f.total, { whole: false })), h("div", { class: "small muted" }, "worth a look this month")),
      f.fixed.minor ? h("span", { class: "tag ok" }, icon("check"), `${money(f.fixed)} sorted`) : null),
    ...counted.slice(0, 8).map((i: any) => row(i, max)),
    // New repeating charges are worth knowing about but aren't money lost: listed apart, outside the total.
    fresh.length ? h("div", { class: "small muted found-sub" }, icon("calendar"), " New repeating charges, not in the total") : null,
    ...fresh.slice(0, 4).map((i: any) => row(i, max, true)),
    f.items.some((i: any) => i.kind === "duplicate" && !i.fixed) ? h("button", { class: "btn", onclick: () => go("capture") }, icon("list"), "Review duplicates") : null);
}

function row(i: any, max: number, aside = false): HTMLElement {
  const [ic, base] = FOUND[i.kind] ?? ["info", i.kind];
  const label = i.kind === "duplicate" && i.times > 2 ? `Charged ${i.times} times` : base;
  return h("div", { class: "row click", title: "See where this came from", onclick: () => i.txn_ids[0] && showSource(i.txn_ids[0]) },
    icon(ic),
    h("div", { class: "grow" }, h("div", {}, i.title), h("div", { class: "small muted" }, label, i.yearly ? ` · ${money(i.yearly, { whole: true })}/yr` : "", i.fixed ? " · removed" : "")),
    h("div", { class: "mini-bar", "aria-hidden": "true" }, h("i", { style: `width:${Math.max(6, (i.amount.minor * 100) / max)}%` })),
    h("span", { class: `amt${i.fixed || aside ? " muted" : ""}` }, money(i.amount)));
}

const MON = ["J", "F", "M", "A", "M", "J", "J", "A", "S", "O", "N", "D"];

export async function coverageCard(): Promise<HTMLElement> {
  const cov: any[] = await call("coverage", { months: 12 });
  const active = cov.filter((a) => a.months.some((m: any) => m.cover !== "none"));
  if (!active.length) return card("Statements", "file", empty("Import a statement to start the timeline"));
  const months = active[0].months.map((m: any) => MON[Number(m.month.slice(5)) - 1]);
  const missing = active.reduce((n, a) => n + a.missing_months, 0);
  return card("Statements", "file",
    h("div", { class: "cov-legend small muted" },
      h("span", {}, h("i", { class: "c full" }), "have"), h("span", {}, h("i", { class: "c partial" }), "part"), h("span", {}, h("i", { class: "c missing" }), "missing"),
      h("span", { class: "grow" }), missing ? h("span", { class: "tag warn" }, `${missing} month${missing > 1 ? "s" : ""} missing`) : h("span", { class: "tag ok" }, icon("check"), "complete")),
    h("div", { class: "cov-row cov-months small muted" }, h("span", { class: "cov-name" }), ...months.map((m: string) => h("span", { class: "c" }, m))),
    ...active.map((a) => h("div", { class: "cov-row" },
      h("span", { class: "cov-name", title: a.name }, a.name),
      ...a.months.map((m: any) => h("span", { class: `c ${m.cover}`, title: `${m.month}: ${m.cover === "full" ? "complete" : m.cover === "partial" ? `${m.pct}% of days` : m.cover === "missing" ? "nothing imported" : "before this account"}` })),
      h("span", { class: "cov-meta small muted" },
        a.breaks.length ? h("span", { class: "tag warn", title: "One statement's closing balance doesn't match the next one's opening: something's missing in between" }, icon("alert"), "gap") : null,
        a.not_adding_up ? h("span", { class: "tag warn" }, `${a.not_adding_up} don't add up`) : null,
        a.next_ready ? h("span", { title: "When the next statement should be ready" }, icon("clock"), shortDate(a.next_ready)) : a.covered_to ? `to ${shortDate(a.covered_to)}` : null))),
    h("div", { class: "small muted" }, "Drop a statement anywhere in the window to fill a gap."));
}

/** This month: where net worth went. */
export async function changeCard(): Promise<HTMLElement | null> {
  let c: any;
  try { c = await call("nw_change"); } catch { return null; }
  const diff = c.end.minor - c.start.minor;
  return card("Net worth this month", "scale",
    h("div", { class: `big-num ${diff >= 0 ? "good" : "bad"}` }, `${diff >= 0 ? "+" : "−"}${money({ minor: Math.abs(diff), currency: c.end.currency }, { whole: true })}`),
    steps([
      { label: "Came in", value: c.income.minor, kind: "base" },
      { label: "− Spent", value: c.spending.minor, kind: "minus" },
      { label: c.markets_other.minor >= 0 ? "+ Markets & other" : "− Markets & other", value: Math.abs(c.markets_other.minor), kind: c.markets_other.minor >= 0 ? "result" : "minus" },
      { label: diff >= 0 ? "Up" : "Down", value: Math.abs(diff), kind: diff >= 0 ? "good" : "bad" },
    ]),
    h("div", { class: "explain" }, icon("info"), "Markets & other = investments moving, home or car value, currency, loan interest."));
}


/** Buffer days: how long your cash would last at your usual daily spending. */
export async function bufferCard(): Promise<HTMLElement | null> {
  let b: any;
  try { b = await call("buffer"); } catch { return null; }
  const max = Math.max(30, ...b.trend.map((x: any) => x[1]), b.days);
  return card("Buffer", "shield",
    h("div", { class: "plan-head" },
      h("div", {}, h("div", { class: `big-num ${b.days >= 30 ? "good" : "bad"}` }, `${b.days} days`), h("div", { class: "small muted" }, `of everyday spending in the bank (${money(b.per_day, { whole: true })}/day)`))),
    h("div", { class: "row", style: "align-items:flex-end;gap:4px;height:46px" },
      ...b.trend.map(([m, d]: [string, number]) => h("div", { title: `${m}: ${d} days`, style: `flex:1;height:${Math.max(4, (d / max) * 42)}px;border-radius:3px;background:var(--accent);opacity:.55` })),
      h("div", { title: `now: ${b.days} days`, style: `flex:1;height:${Math.max(4, (b.days / max) * 42)}px;border-radius:3px;background:var(--accent)` })),
    h("div", { class: "explain" }, icon("info"), "30+ days means this month's bills are paid with last month's money, not the next paycheque."));
}

/** Yours / theirs / shared spending this month. */
export async function personCard(): Promise<HTMLElement | null> {
  let d: any;
  try { d = await call("by_person"); } catch { return null; }
  if (!d.people.length || d.people.every((p: any) => p.owner === "unset")) {
    return card("Yours, theirs, shared", "users", h("div", { class: "small muted" }, "Say whose each account is in My numbers to split spending by person."),
      h("button", { class: "btn", onclick: () => go("inputs") }, icon("edit"), "Set in My numbers"));
  }
  const total = d.people.reduce((a: number, p: any) => a + p.total.minor, 0) || 1;
  return card("Yours, theirs, shared", "users",
    ...d.people.map((p: any) => h("div", { class: "row" },
      h("b", { style: "width:90px" }, p.name),
      h("div", { class: "grow" }, h("div", { class: "bar" }, h("i", { style: `width:${(p.total.minor / total) * 100}%` })),
        h("div", { class: "small muted" }, p.top.slice(0, 3).map((t: any) => t[0]).join(" · "))),
      h("b", {}, money(p.total, { whole: true })))));
}
