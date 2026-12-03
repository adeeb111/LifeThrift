import { showSource } from "../source";
import { call, exec } from "../api";
import { amt, bar, busy, card, empty, field, h, icon, isoToday, modal, money, shortDate, spark, tabs, toast, toMinor } from "../ui";
import { newAccount } from "./capture";
import { bufferCard, changeCard } from "../review";

let tab = "accounts";
let filter = { q: "", account_id: "" };
let month = isoToday().slice(0, 7);

export default async function moneyPage(root: HTMLElement) {
  const redo = () => { root.replaceChildren(); moneyPage(root); };
  root.append(h("header", { class: "page" }, h("h1", {}, "Accounts & bills"), h("div", { class: "spacer" }),
    h("button", { class: "btn", onclick: async () => { if (await newAccount()) redo(); } }, icon("bank"), "Account"),
    h("button", { class: "btn primary", onclick: () => addTxn(redo) }, icon("plus"), "Transaction")));
  root.append(tabs([["accounts", "Accounts", "bank"], ["txns", "Transactions", "list"], ["bills", "Bills", "calendar"], ["budget", "Budget", "chart"], ["flow", "Cash flow", "clock"], ["debt", "Debt", "scale"]], tab, (k) => { tab = k; redo(); }));
  const body = h("div", {}, busy());
  root.append(body);
  const s = await call("settings_get");
  const pages: Record<string, () => Promise<void>> = {
    accounts: () => accounts(body),
    txns: () => txns(body),
    budget: () => budget(body, s.currency),
    flow: async () => {
      // Past months and the next 60 days, one tab.
      const past = h("div", {}), next = h("div", {});
      await Promise.all([flow(past, s.currency), ahead(next, s.currency)]);
      body.replaceChildren(past, h("div", { style: "height:14px" }), next);
    },
    bills: () => bills(body),
    debt: () => debt(body, s.currency),
  };
  await pages[tab]();
}

async function txns(body: HTMLElement) {
  const [rows, accts, cats] = await Promise.all([call<any[]>("transactions", filter), call<any[]>("accounts"), call<any[]>("categories")]);
  const q = h("input", { placeholder: "Search", value: filter.q, style: "width:220px" });
  const a = h("select", {}, h("option", { value: "" }, "All accounts"), ...accts.map((x) => h("option", { value: x.id, selected: x.id === filter.account_id }, x.name)));
  const apply = () => { filter = { q: q.value, account_id: a.value }; txns(body); };
  q.addEventListener("keydown", (e) => e.key === "Enter" && apply());
  a.addEventListener("change", apply);
  const catSel = (t: any) => {
    const sel = h("select", { "aria-label": "Category", style: "max-width:160px" }, h("option", { value: "" }, "—"), ...cats.map((c) => h("option", { value: c.id, selected: c.id === t.category_id }, c.name)));
    sel.addEventListener("change", async () => {
      try {
        await exec("money", { cmd: "categorize_transaction", id: t.id, category_id: sel.value || null });
        // Learn it: every future (and uncategorized past) charge from this
        // merchant gets the same category. One tap undoes it.
        if (sel.value && t.pattern && t.pattern.length >= 3) {
          const cat = cats.find((c) => c.id === sel.value)?.name ?? "";
          await exec("money", { cmd: "set_merchant_alias", id: crypto.randomUUID(), pattern: t.pattern, name: t.merchant, category_id: sel.value });
          toast(`Learned: ${t.merchant} → ${cat}`, false, { label: "Undo", icon: "x", run: async () => {
            try { await exec("money", { cmd: "remove_merchant_alias", pattern: t.pattern }); toast("Rule removed. Lines it already sorted keep that category."); } catch (e) { toast(String(e), true); }
          } });
        }
      } catch (e) { toast(String(e), true); }
    });
    return sel;
  };
  body.replaceChildren(h("div", { style: "display:flex;gap:8px;margin-bottom:10px" }, h("span", { style: "display:flex;align-items:center" }, icon("search")), q, a),
    rows.length
      ? h("table", {}, h("thead", {}, h("tr", {}, h("th", {}, "Date"), h("th", {}, "Payee"), h("th", {}, "Account"), h("th", {}, "Category"), h("th", { class: "r" }, "Amount"))),
          h("tbody", {}, ...rows.map((t) => h("tr", { class: "click", title: "Where this came from", style: t.status === "void" ? "opacity:.45;text-decoration:line-through" : "",
            onclick: (e: Event) => { if (!(e.target as HTMLElement).closest("select,button,input")) showSource(t.id); } },
            h("td", {}, shortDate(t.date)),
            h("td", {}, t.payee ?? t.memo ?? "", t.who ? h("span", { class: "tag", style: "margin-left:6px", title: "From the e-Transfer email" }, icon("user"), t.who) : null, t.transfer ? h("span", { class: "tag", style: "margin-left:6px" }, "transfer") : null, t.refund ? h("span", { class: "tag ok", style: "margin-left:6px" }, "refund") : null),
            h("td", { class: "muted" }, t.account),
            h("td", {}, t.transfer ? h("span", { class: "muted small" }, "not spending") : catSel(t)),
            h("td", { class: "r" }, amt(t.amount))))))
      : empty("No transactions here. Import a bank file in Capture."));
}

async function addTxn(done: () => void) {
  const accts: any[] = await call("accounts");
  if (!accts.length) return toast("Add an account first", true);
  const a = h("select", {}, ...accts.map((x) => h("option", { value: x.id }, x.name)));
  const date = h("input", { type: "date", value: isoToday() });
  const payee = h("input", {});
  const value = h("input", { placeholder: "-12.50 for money out", inputmode: "decimal" });
  await modal("Transaction", h("div", { class: "grid g2" }, field("Account", a), field("Date", date), field("Payee", payee), field("Amount", value)),
    [{ label: "Add", primary: true, run: async () => {
      const acct = accts.find((x) => x.id === a.value);
      const m = toMinor(value.value, acct.balance.currency);
      if (m === null || m === 0) { toast("Enter an amount, negative for money out", true); return false; }
      await exec("money", { cmd: "add_transaction", id: crypto.randomUUID(), account_id: a.value, source_kind: "manual",
        txn: { posted_on: date.value, amount: { minor: m, currency: acct.balance.currency }, counterparty: payee.value || null, memo: null, source_ref: null } });
      done();
    } }]);
}

async function budget(body: HTMLElement, currency: string) {
  const [lines, cats] = await Promise.all([call<any[]>("budgets", { month }), call<any[]>("categories")]);
  const m = h("input", { type: "month", value: month });
  m.addEventListener("change", () => { month = m.value; budget(body, currency); });
  const set = async () => {
    const c = h("select", {}, ...cats.filter((x) => x.kind === "expense").map((x) => h("option", { value: x.id }, x.name)));
    const t = h("input", { inputmode: "decimal" });
    const roll = h("input", { type: "checkbox" });
    await modal("Monthly budget", h("div", { class: "grid g2" }, field("Category", c), field("Amount", t), h("label", { style: "display:flex;gap:6px;align-items:center" }, roll, "Carry over what's left")),
      [{ label: "Save", primary: true, run: async () => {
        const v = toMinor(t.value, currency);
        if (v === null || v < 0) { toast("Enter an amount", true); return false; }
        await exec("money", { cmd: "set_budget", id: crypto.randomUUID(), category_id: c.value, month, target: { minor: v, currency }, rollover: roll.checked });
        budget(body, currency);
      } }]);
  };
  body.replaceChildren(h("div", { style: "display:flex;gap:8px;margin-bottom:12px" }, m, h("button", { class: "btn", onclick: set }, icon("plus"), "Budget")),
    lines.length
      ? card("Spent vs budget", "chart", ...lines.map((l) => h("div", { class: "row" }, h("span", { style: "width:160px" }, l.name),
          h("div", { class: "grow" }, bar(l.used_pct, l.used_pct > 100)),
          h("span", { class: "amt small", style: "width:190px;text-align:right" }, `${money(l.spent, { whole: true })} of ${money({ ...l.target, minor: l.target.minor + l.carried_in.minor }, { whole: true })}`))))
      : empty("No budgets for this month"));
}

async function flow(body: HTMLElement, currency: string) {
  const r = await call("cash_flow", { currency });
  const f = r.flow;
  const max = Math.max(1, ...r.by_category.map((c: any) => c.spent.minor));
  body.replaceChildren(h("div", { class: "grid g3" },
    card("In", "arrowDown", h("div", { class: "stat in" }, money(f.income, { whole: true }))),
    card("Out", "arrowUp", h("div", { class: "stat out" }, money(f.expenses, { whole: true }))),
    card("Left", "wallet", h("div", { class: `stat ${f.net.minor >= 0 ? "in" : "out"}` }, money(f.net, { whole: true })))),
    h("div", { style: "height:14px" }),
    card("Where it went", "chart",
      f.uncategorized_count ? h("div", { class: "small muted" }, `${f.uncategorized_count} without a category`) : null,
      ...(r.by_category.length ? r.by_category.map((c: any) => h("div", { class: "row" }, h("span", { style: "width:160px" }, c.name), h("div", { class: "grow" }, bar((c.spent.minor / max) * 100)), h("span", { class: "amt", style: "width:110px;text-align:right" }, money(c.spent, { whole: true })))) : [empty("No spending this month")])),
    h("div", { class: "small muted", style: "margin-top:8px" }, "Transfers between your accounts aren't counted as spending."));
}

async function bills(body: HTMLElement) {
  const rows: any[] = await call("recurring");
  let untracked: any[] = [];
  try { untracked = await call("recurring_untracked"); } catch {}
  const track = untracked.length ? card(`${untracked.length} repeating charges not on your bills list`, "calendar",
    h("div", { class: "small muted" }, "Track them to get reminders and see them in the cash forecast."),
    ...untracked.slice(0, 8).map((u) => h("div", { class: "row" }, h("span", { class: "grow" }, u.name), h("span", { class: "small muted" }, `every ~${u.recurring.cadence_days}d`),
      h("span", { class: "amt" }, money(u.recurring.typical)),
      h("button", { class: "btn", onclick: async (e: Event) => {
        const row = (e.currentTarget as HTMLElement).closest(".row"); // read before the await: currentTarget is gone after it
        const btn = e.currentTarget as HTMLButtonElement;
        if (btn.disabled) return;
        btn.disabled = true;
        const cad = u.recurring.cadence_days;
        const rec = cad <= 9 ? "weekly" : cad <= 18 ? "biweekly" : cad <= 45 ? "monthly" : cad <= 120 ? "quarterly" : "yearly";
        try {
          await exec("household", { cmd: "add_obligation", obligation: { id: crypto.randomUUID(), title: u.name, kind: "bill", due_on: u.recurring.next_expected, recurrence: rec, amount: { ...u.recurring.typical, minor: Math.abs(u.recurring.typical.minor) }, linked_asset: null, document_id: null, source_clause: null } });
          row?.remove();
          toast(`Tracking ${u.name}`);
        } catch (err) { btn.disabled = false; toast(String(err), true); }
      } }, icon("plus"), "Track")))) : null;
  body.replaceChildren(rows.length
    ? card("Repeating charges", "calendar", ...rows.map((r) => billRow(r, () => bills(body))))
    : empty("Repeating charges show up after 3 similar payments"));
  if (track) body.prepend(track, h("div", { style: "height:14px" }));
}

async function ahead(body: HTMLElement, currency: string) {
  const days: [string, any][] = await call("forecast", { days: 60, currency });
  const low = days.reduce((a, d) => (d[1].minor < a[1].minor ? d : a), days[0]);
  body.replaceChildren(card("Cash, next 60 days", "clock",
    h("div", { style: "display:flex;gap:20px;align-items:center" }, h("div", {}, h("div", { class: "small muted" }, "Lowest"), h("div", { class: `stat ${low && low[1].minor < 0 ? "out" : ""}` }, money(low?.[1], { whole: true })), h("div", { class: "small muted" }, low ? shortDate(low[0]) : "")),
      (() => { const s = spark(days.map((d) => d[1].minor)); s.setAttribute("style", "width:100%;height:80px"); return s; })())),
    h("div", { class: "small muted", style: "margin-top:8px" }, "Uses your bills, due dates and repeating charges. A guide, not a promise."));
}

async function debt(body: HTMLElement, currency: string) {
  const p = h("input", { value: "20000", inputmode: "decimal" });
  const r = h("input", { value: "0.0699" });
  const pay = h("input", { value: "450", inputmode: "decimal" });
  const extra = h("input", { value: "0", inputmode: "decimal" });
  const out = h("div", {});
  const run = async () => {
    try {
      const [a, b] = await Promise.all([
        call("amortize", { principal: p.value, annual_rate: r.value, payment: pay.value, extra: "0", currency }),
        call("amortize", { principal: p.value, annual_rate: r.value, payment: pay.value, extra: extra.value, currency }),
      ]);
      out.replaceChildren(h("div", { class: "grid g2", style: "margin-top:12px" },
        card("As is", "clock", h("div", { class: "stat" }, `${a.paid_off_after_months} mo`), h("div", { class: "small muted" }, `Interest ${money(a.total_interest, { whole: true })}`)),
        card("With extra", "check", h("div", { class: "stat in" }, `${b.paid_off_after_months} mo`), h("div", { class: "small muted" }, `Saves ${money({ minor: a.total_interest.minor - b.total_interest.minor, currency }, { whole: true })}`))));
    } catch (e) { out.replaceChildren(h("div", { class: "note warn" }, icon("alert"), String(e))); }
  };
  body.replaceChildren(card("Loan payoff", "bank", h("div", { class: "grid g4" }, field("Owing", p), field("Yearly rate (0.0699 = 6.99%)", r), field("Monthly payment", pay), field("Extra each month", extra)),
    h("button", { class: "btn primary", style: "margin-top:10px", onclick: run }, icon("chart"), "Work it out")), out);
  run();
}


/** Where to cancel, from how it's billed. Generic on purpose: we only say what's reliably true. */
function cancelHint(name: string): string {
  const n = name.toUpperCase();
  if (n.includes("APPLE") || n.includes("ITUNES")) return "Billed by Apple: iPhone Settings → your name → Subscriptions.";
  if (n.includes("GOOGLE")) return "Billed by Google: Play Store → profile → Payments & subscriptions.";
  if (n.includes("PAYPAL")) return "Billed through PayPal: PayPal → Settings → Automatic payments.";
  if (n.includes("AMAZON") || n.includes("PRIME")) return "Amazon: Your Account → Memberships & subscriptions.";
  return "Cancel in the service's account settings, and keep a screenshot of the confirmation.";
}

function billRow(r: any, redo: () => void): HTMLElement {
  const set = async (state: string) => {
    try { await exec("money", { cmd: "set_recurring_state", merchant: r.counterparty, state, since: isoToday() }); redo(); } catch (e) { toast(String(e), true); }
  };
  const off = r.state !== "active";
  return h("div", { class: `row${off ? " muted" : ""}` },
    h("span", { class: "tag" }, off ? r.state : shortDate(r.next_expected)), h("span", { class: "grow" }, r.counterparty),
    h("span", { class: "small muted" }, r.cadence_days >= 300 ? "yearly" : `every ~${r.cadence_days}d`),
    r.change_minor > 0 && !off ? h("span", { class: "tag warn" }, `+${money({ minor: r.change_minor, currency: r.latest.currency })}`) : null,
    h("span", { class: "amt", style: "width:90px;text-align:right" }, money(r.typical)),
    off
      ? h("button", { class: "btn ghost", onclick: () => set("active") }, icon("refresh"), "Resume")
      : h("span", { style: "display:flex;gap:4px" },
          h("button", { class: "btn ghost", title: "Leave it out of forecasts for now", onclick: () => set("paused") }, icon("clock"), "Pause"),
          h("button", { class: "btn ghost", title: "Cancelled: we'll flag it if it charges again", onclick: async () => {
            await modal(`Cancel ${r.counterparty}`, h("div", { class: "grid", style: "gap:8px" },
              h("div", { class: "explain" }, icon("info"), cancelHint(r.counterparty)),
              h("div", { class: "small muted" }, "Mark it cancelled once you've done it. If it charges again, it shows up in Money found.")),
              [{ label: "I cancelled it", primary: true, run: () => set("cancelled") }]);
          } }, icon("x"), "Cancel")));
}

async function accounts(body: HTMLElement) {
  const [list, chg, buf] = await Promise.all([call<any[]>("accounts"), changeCard(), bufferCard()]);
  // One total per currency: never add dollars and taka together.
  const totals = new Map<string, number>();
  for (const x of list) totals.set(x.balance.currency, (totals.get(x.balance.currency) ?? 0) + x.balance.minor);
  const accts = card("Accounts", "bank",
    ...(list.length
      ? list.map((a) => h("div", { class: "row" }, h("span", { class: "grow" }, a.name), h("span", { class: "small muted" }, a.last_activity ? shortDate(a.last_activity) : ""), amt(a.balance, false)))
      : [empty("No accounts yet")]),
    ...[...totals].map(([cur, minor]) => h("div", { class: "row", style: "border-top:1px solid var(--line);padding-top:8px" }, h("b", { class: "grow" }, totals.size > 1 ? `Total ${cur}` : "Total"), h("b", { class: "amt" }, money({ minor, currency: cur }, { whole: true })))));
  body.replaceChildren(h("div", { class: "grid g2", style: "align-items:start" }, accts, h("div", { class: "grid", style: "gap:14px" }, chg, buf)));
}
