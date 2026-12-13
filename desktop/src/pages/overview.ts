// Overview answers three questions and nothing else:
//   1. Am I okay this month?        (pace hero + 4 tiles)
//   2. What needs me?               (one merged list, top 5)
//   3. Am I on track long-term?     (net worth, retirement, tax)
// Everything else lives on its own page.
import { call, exec } from "../api";
import { busy, empty, h, icon, modal, money, toast } from "../ui";
import { refreshNav } from "../main";
import { paceChart, ring, waterfall } from "../charts";
import { go } from "../main";
import { showSource } from "../source";

const VERDICT: Record<string, [string, string]> = {
  on_track: ["On track", "check"],
  tight: ["Tight", "alert"],
  over: ["Spending more than comes in", "alert"],
};

type Todo = { rank: number; icon: string; text: string; detail?: string; warn?: boolean; run: () => void };

export default async function overview(root: HTMLElement) {
  root.append(h("header", { class: "page" }, h("h1", {}, "Overview")), busy());
  const s = await call("settings_get");
  const cur = s.currency;
  const safe = <T,>(p: Promise<T>) => p.catch(() => null);
  const [b, p, buf, found, health, cov, nw, ret, tax] = await Promise.all([
    call("briefing", { currency: cur }), call("pace", { currency: cur }),
    safe(call("buffer")), safe(call("money_found")), safe(call<any[]>("health")), safe(call<any[]>("coverage", { months: 3 })),
    safe(call("nw_change")), safe(call("retirement")), safe(call("tax_year")),
  ]);
  root.lastElementChild!.remove();
  const usage = await safe(call("usage_get"));
  if (usage && !usage.usage) {
    const on = new Set(((await safe(call<any[]>("features"))) ?? []).filter((f) => f.enabled).map((f) => f.key));
    root.append(askUsage(on, () => { root.replaceChildren(); overview(root); }));
  }
  root.append(
    section("This month"), month(p, buf),
    h("div", { class: "grid g2 ov-low" },
      h("div", {}, section("Needs you"), needs(b, found, health, cov)),
      h("div", {}, section("Long term"), longTerm(b, nw, ret, tax))),
  );
}

/* Asked once (IDEA-001): what you'll use LifeThrift for. Pages you didn't pick hide; your data stays. */
const USES: [string, string, string, string | null][] = [
  ["spending", "Spending", "wallet", null],
  ["receipts", "Receipts", "receipt", "capture"],
  ["bills", "Bills & dates", "calendar", "household"],
  ["investing", "Investing", "trending-up", "invest"],
  ["tax", "Tax", "tax", "tax"],
  ["planning", "Planning ahead", "plan", "plan"],
  ["invoices", "Invoices", "file", "invoice"],
  ["notes", "Notes & tasks", "list", "desk"],
];
function askUsage(on: Set<string>, done: () => void): HTMLElement {
  // Start from what's switched on now, so answering never hides something already in use by surprise.
  const picked = new Set(USES.filter(([, , , mod]) => !mod || on.has(mod)).map(([k]) => k));
  const chips = USES.map(([k, label, ic]) => {
    const b = h("button", { class: `btn${picked.has(k) ? " primary" : ""}`, "aria-pressed": String(picked.has(k)) }, icon(ic), label) as HTMLButtonElement;
    b.addEventListener("click", () => {
      picked.has(k) ? picked.delete(k) : picked.add(k);
      b.classList.toggle("primary", picked.has(k));
      b.setAttribute("aria-pressed", String(picked.has(k)));
    });
    return b;
  });
  return h("section", { class: "card", style: "margin-bottom:14px" },
    h("div", { class: "row" }, icon("help"), h("b", { class: "grow" }, "What will you use LifeThrift for?")),
    h("div", { style: "display:flex;gap:6px;flex-wrap:wrap;margin:8px 0" }, ...chips),
    h("div", { style: "display:flex;gap:8px;align-items:center" },
      h("button", { class: "btn primary", onclick: async () => {
        try {
          for (const [k, , , mod] of USES) if (mod) await exec("core", { cmd: "set_module", module: mod, enabled: picked.has(k) });
          await call("usage_set", { usage: [...picked] });
          await refreshNav();
          toast("Set. Change it any time in Vault → Modules.");
          done();
        } catch (e) { toast(String(e), true); }
      } }, "Done"),
      h("span", { class: "small muted" }, "Hidden pages keep their data.")));
}

const box = (...kids: (Node | string | null | false)[]) => h("section", { class: "card" }, ...kids);
const section = (t: string) => h("h2", { class: "ov-sec" }, t);

/* 1. Am I okay this month? */
function month(p: any, buf: any): HTMLElement {
  if (!p.projected_income.minor && !p.spent_so_far.minor) {
    return box(empty("Nothing for this month yet. Add your latest statement to see how it is going"),
      h("button", { class: "btn primary", onclick: () => go("capture") }, icon("scan"), "Add files"));
  }
  const [label, ic] = VERDICT[p.status];
  const net = p.projected_net;
  const tile = (k: string, ic2: string, v: Node | string, title = "") => h("div", { class: "chip", title }, h("div", { class: "k" }, icon(ic2), k), h("div", { class: "v" }, v));
  const per = (v: string) => h("span", {}, v, h("span", { class: "small muted" }, " /day"));
  return h("section", { class: "card" },
    h("div", { class: "hero" },
      h("div", { class: "verdict" },
        h("span", { class: `pill ${p.status === "on_track" ? "" : p.status}` }, icon(ic), label),
        h("div", { class: `big ${net.minor < 0 ? "amt out" : ""}` }, `${net.minor >= 0 ? "+" : ""}${money(net, { whole: true })}`),
        h("div", { class: "muted" }, net.minor >= 0 ? "left at month end, at this pace" : "short at month end, at this pace"),
        p.runs_out_day ? h("div", { class: "note warn", style: "margin-top:8px" }, icon("alert"), `Cash could hit zero around day ${p.runs_out_day}`) : null,
        p.low_data ? h("div", { class: "small muted", style: "margin-top:6px" }, "Rough until you have 2 months of statements.") : null,
        h("button", { class: "btn ghost small", style: "margin-top:10px", onclick: () => showWhy() }, icon("help"), "Why?")),
      h("div", {}, paceChart(p.points, !p.break_even),
        h("div", { class: "legend" }, h("span", {}, h("i", {}), "spent"), h("span", {}, h("i", { class: "dash" }), "at this pace"), h("span", {}, h("i", { class: "inc" }), "money in")))),
    h("div", { class: "chips" },
      tile("Safe to spend", "wallet", per(money(p.safe_per_day, { whole: true })), "Per day for the rest of the month and still break even"),
      tile("Bills left", "calendar", money(p.bills_left, { whole: true })),
      buf ? tile("Buffer", "shield", h("span", { class: buf.days >= 30 ? "" : "warn" }, `${buf.days} days`), "How long your cash lasts at usual spending. 30+ is comfortable.") : null,
      tile("Saving", "piggy", h("span", { class: p.savings_rate_pct < 0 ? "warn" : "" }, `${p.savings_rate_pct}%`), "Share of money in that you kept this month")));
}

/* 2. What needs me? One list, worst first, each row goes where it's fixed. */
function needs(b: any, found: any, health: any[] | null, cov: any[] | null): HTMLElement {
  const t: Todo[] = [];
  if (b.conflicts) t.push({ rank: 0, icon: "alert", warn: true, text: `${b.conflicts} change${b.conflicts > 1 ? "s" : ""} from another device`, run: () => go("vault") });
  for (const d of b.due_soon) {
    if (d.days_left > 3) continue;
    t.push({ rank: 1, icon: "calendar", warn: true, text: d.title, detail: d.days_left < 0 ? "late" : d.days_left === 0 ? "today" : `in ${d.days_left}d`, run: () => go("money") });
  }
  if (found) for (const i of found.items.filter((x: any) => !x.fixed && x.kind !== "new_repeating").slice(0, 3)) {
    const why = i.kind === "duplicate" ? (i.times > 2 ? `charged ${i.times} times` : "charged twice") : i.kind === "fee" ? "fees" : i.kind === "after_cancel" ? "after you cancelled" : "price went up";
    t.push({ rank: 2, icon: i.kind === "duplicate" ? "copy" : i.kind === "fee" ? "bank" : i.kind === "after_cancel" ? "x" : "arrowUp", text: i.title, detail: `${why} · ${money(i.amount)}`, run: () => (i.txn_ids[0] ? showSource(i.txn_ids[0]) : go("spending")) });
  }
  if (b.review_queue) t.push({ rank: 3, icon: "receipt", text: `${b.review_queue} to review`, run: () => go("capture") });
  for (const a of b.alerts.slice(0, 3)) t.push({ rank: 4, icon: "bell", text: a.title, detail: a.detail, run: () => go("radar") });
  const gaps = (cov ?? []).filter((a) => a.missing_months || a.breaks.length);
  if (gaps.length) t.push({ rank: 5, icon: "file", text: `Missing statements: ${gaps.map((a) => a.name).join(", ")}`, run: () => go("capture") });
  for (const c of (health ?? []).filter((c) => !c.ok)) t.push({ rank: 6, icon: c.icon, text: c.label, detail: String(c.count), run: () => go(c.go) });

  t.sort((x, y) => x.rank - y.rank);
  if (!t.length) return box(h("div", { class: "row" }, icon("check"), h("span", { class: "grow" }, "Nothing needs you right now")));
  const row = (x: Todo) => h("div", { class: "row click todo", onclick: x.run },
    h("span", { class: x.warn ? "warn" : "muted" }, icon(x.icon)), h("span", { class: "grow" }, x.text),
    x.detail ? h("span", { class: `small ${x.warn ? "warn" : "muted"}` }, x.detail) : null, h("span", { class: "muted" }, icon("chevron")));
  const el = box(...t.slice(0, 5).map(row));
  if (t.length > 5) {
    const more = h("button", { class: "btn ghost small", onclick: () => { more.replaceWith(...t.slice(5).map(row)); } }, `${t.length - 5} more`);
    el.append(more);
  }
  return el;
}

/* 3. Am I on track long-term? Three lines, each opens its page. */
function longTerm(b: any, nw: any, ret: any, tax: any): HTMLElement {
  const line = (ic: string, label: string, value: Node | string, sub: Node | string | null, page: string) =>
    h("div", { class: "row click lt-line", onclick: () => go(page) },
      h("span", { class: "muted" }, icon(ic)),
      h("div", { class: "grow" }, h("div", { class: "small muted" }, label), h("div", { class: "lt-val" }, value)),
      sub, h("span", { class: "muted" }, icon("chevron")));

  const diff = nw ? nw.end.minor - nw.start.minor : 0;
  const worth = line("scale", "Net worth", money(b.net_worth.net, { whole: true }),
    nw && (diff || b.net_worth.net.minor) ? h("span", { class: `tag ${diff >= 0 ? "ok" : "warn"}` }, `${diff >= 0 ? "+" : "−"}${money({ minor: Math.abs(diff), currency: nw.end.currency }, { whole: true })} this month`) : null, "money");

  let retire: HTMLElement;
  if (!ret || ret.needs) retire = line("sunset", "Retirement", h("span", { class: "muted" }, "Add your birth year"), null, "inputs");
  else {
    const pct = ret.chance?.success_pct ?? Math.min(100, ret.plan.on_track_pct);
    const r = ring(pct, "Chance", pct < 50); r.setAttribute("style", "width:40px");
    retire = line("sunset", `Retire at ${ret.input.retire_age}`, `${pct}% chance`, r, "plan");
  }

  let taxLine: HTMLElement;
  if (!tax) taxLine = line("tax", "Tax", h("span", { class: "muted" }, "Not set up"), null, "tax");
  // No income entered: an estimate of $0 back would read as a real answer.
  else if (!tax.year.estimate.total_income) taxLine = line("tax", `Tax ${tax.year.year}`, h("span", { class: "muted" }, "Add your T4"), null, "tax");
  else {
    const e = tax.year.estimate, good = e.refund >= 0;
    taxLine = line("tax", `Tax ${tax.year.year}`, h("span", { class: good ? "" : "warn" }, `${good ? "+" : "−"}${money({ minor: Math.abs(e.refund), currency: "CAD" }, { whole: true })}`),
      h("span", { class: "small muted" }, good ? "refund" : "to pay"), "tax");
  }
  const missing: string[] = b.net_worth.missing_fx ?? [];
  const fx = missing.length ? h("div", { class: "note warn" }, icon("alert"), ` Left out: ${[...new Set(missing)].join(", ")}. No exchange rate yet. `,
    h("button", { class: "btn ghost small", onclick: () => go("vault") }, "Update rates")) : null;
  return box(worth, fx, retire, taxLine);
}

/* "Why did I spend more?" — the change in plain reasons, each one openable down to the bank line. */
const WHY: Record<string, [string, string]> = {
  one_time: ["star", "One-time buys"],
  new_places: ["plus", "New places"],
  bills: ["calendar", "Bills"],
  more_often: ["repeat", "Went more often"],
  paid_more: ["arrowUp", "Paid more each time"],
  stopped: ["x", "Stopped going"],
};

async function showWhy() {
  const w = await call("why");
  const change = w.this_total.minor - w.base_total.minor;
  const cur = w.this_total.currency;
  const m = (minor: number) => money({ minor, currency: cur }, { whole: true });
  const signed = (minor: number) => `${minor >= 0 ? "+" : "−"}${m(Math.abs(minor))}`;
  if (!w.this_total.minor && !w.base_total.minor) {
    return modal("Why?", empty("Add statements for two months to compare"), []);
  }
  const top = w.reasons.slice(0, 6);
  const rest = w.reasons.slice(6).reduce((a: number, r: any) => a + r.delta.minor, 0);
  const steps = [...top.map((r: any) => ({ label: WHY[r.key]?.[1] ?? r.key, value: r.delta.minor })), ...(rest ? [{ label: "Other", value: rest }] : [])];
  const visits = (sh: any) => sh.base_count && sh.this_count ? `${sh.base_count} → ${sh.this_count} visits` : sh.this_count ? `${sh.this_count} visit${sh.this_count > 1 ? "s" : ""}` : "none now";
  const each = (sh: any) => sh.base_avg && sh.this_avg && sh.base_avg.minor !== sh.this_avg.minor ? ` · ${m(sh.base_avg.minor)} → ${m(sh.this_avg.minor)} each` : "";
  const list = h("div", {}, ...w.reasons.map((r: any) => {
    const [ic, label] = WHY[r.key] ?? ["info", r.key];
    const shops = h("div", { style: "display:none;padding:2px 0 6px 28px" }, ...r.shops.slice(0, 8).map((sh: any) =>
      h("div", { class: `row small${sh.txn_ids.length ? " click" : ""}`, tabindex: sh.txn_ids.length ? "0" : null, onclick: () => sh.txn_ids[0] && showSource(sh.txn_ids[0]) },
        h("span", { class: "grow" }, sh.name), h("span", { class: "muted" }, visits(sh) + each(sh)), h("b", { class: sh.delta.minor > 0 ? "warn" : "" }, signed(sh.delta.minor)))));
    const head = h("div", { class: "row click", tabindex: "0", onclick: () => { shops.style.display = shops.style.display === "none" ? "" : "none"; } },
      h("span", { class: "muted" }, icon(ic)), h("span", { class: "grow" }, label), h("b", { class: r.delta.minor > 0 ? "warn" : "" }, signed(r.delta.minor)));
    return h("div", { style: "border-bottom:1px solid var(--line)" }, head, shops);
  }));
  await modal(`${change >= 0 ? "Spent" : "Saved"} ${m(Math.abs(change))} ${change >= 0 ? "more" : ""}`.trim(),
    h("div", {},
      h("div", { class: "small muted", style: "margin-bottom:8px" }, `${w.this_label} vs ${w.base_label}`),
      waterfall({ label: w.base_label, value: w.base_total.minor }, steps, { label: w.this_label, value: w.this_total.minor }),
      list,
      h("div", { class: "small muted", style: "margin-top:8px" }, icon("info"), " Tap a reason to see the shops; tap a shop to see the bank line.")),
    [], { closeLabel: "Close" });
}
