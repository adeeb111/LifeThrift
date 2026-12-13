import { showSource } from "../source";
import { call, exec } from "../api";
import { amt, bar, busy, card, empty, field, h, icon, isoToday, modal, money, shortDate, spark, tabs, toast, toMinor, EXP_OF } from "../ui";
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
  root.append(tabs([["accounts", "Accounts", "bank"], ["txns", "Transactions", "list"], ["bills", "Bills", "calendar"], ["budget", "Budget", "chart"], ["flow", "Cash flow", "clock"], ["debt", "Debt", "scale"], ["goals", "Goals", "gift"], ["rules", "Rules", "sliders"]], tab, (k) => { tab = k; redo(); }));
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
    rules: () => rulesTab(body, s.currency),
    goals: () => goalsTab(body, s.currency),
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
            h("td", {}, shortDate(t.date), t.locked ? h("span", { class: "muted", title: "Reconciled and locked", style: "margin-left:4px" }, icon("lock")) : null),
            h("td", {}, t.payee ?? t.memo ?? "", t.who ? h("span", { class: "tag", style: "margin-left:6px", title: "From the e-Transfer email" }, icon("user"), t.who) : null, t.transfer ? h("span", { class: "tag", style: "margin-left:6px" }, "transfer") : null, t.refund ? h("span", { class: "tag ok", style: "margin-left:6px" }, "refund") : null),
            h("td", { class: "muted" }, t.account),
            h("td", {}, t.transfer ? h("span", { class: "muted small" }, "not spending")
              : t.parts?.length ? h("button", { class: "btn ghost", title: t.parts.map((p: any) => p.category ?? "—").join(" · "), onclick: () => splitTxn(t, cats, () => txns(body)) }, icon("split"), `Split · ${t.parts.length}`)
              : h("span", { style: "display:flex;gap:4px;align-items:center" }, catSel(t),
                  t.status === "void" ? null : h("button", { class: "btn ghost", title: "Split across categories", "aria-label": "Split", onclick: () => splitTxn(t, cats, () => txns(body)) }, icon("split")))),
            h("td", { class: "r" }, amt(t.amount))))))
      : empty("No transactions here. Import a bank file in Capture."));
}

/* One line, several categories (a Costco run: groceries + household). Parts must add up to the cent. */
async function splitTxn(t: any, cats: any[], done: () => void) {
  const cur = t.amount.currency, sign = Math.sign(t.amount.minor), total = Math.abs(t.amount.minor);
  const list = h("div", { class: "grid", style: "gap:6px" });
  const left = h("div", { class: "small" });
  const rows: { sel: HTMLSelectElement; amount: HTMLInputElement }[] = [];
  const fmt = (m: number) => money({ minor: m, currency: cur });
  const update = () => {
    const sum = rows.reduce((a, r) => a + (toMinor(r.amount.value, cur) ?? 0), 0);
    left.replaceChildren(sum === total ? h("span", { class: "tag ok" }, icon("check"), "Adds up") : h("span", { class: "tag warn" }, `${fmt(total - sum)} left`));
  };
  const add = (cat = "", minor = 0) => {
    const sel = h("select", { "aria-label": "Category" }, h("option", { value: "" }, "—"), ...cats.map((c) => h("option", { value: c.id, selected: c.id === cat }, c.name))) as HTMLSelectElement;
    const amount = h("input", { inputmode: "decimal", "aria-label": "Amount", value: minor ? (minor / 10 ** EXP_OF(cur)).toFixed(EXP_OF(cur)) : "" }) as HTMLInputElement;
    amount.addEventListener("input", update);
    const row = { sel, amount };
    rows.push(row);
    const el = h("div", { style: "display:flex;gap:6px" }, sel, amount, h("button", { class: "btn ghost", "aria-label": "Remove part", onclick: () => { rows.splice(rows.indexOf(row), 1); el.remove(); update(); } }, icon("x")));
    list.append(el);
    update();
  };
  if (t.parts?.length) t.parts.forEach((p: any) => add(p.category_id ?? "", Math.abs(p.amount)));
  else { add(t.category_id ?? "", total); add(); }
  const send = (parts: any[]) => exec("money", { cmd: "split_transaction", id: t.id, parts });
  await modal(`Split ${fmt(total)}`, h("div", {}, list,
    h("div", { style: "display:flex;gap:8px;align-items:center;margin-top:8px" }, h("button", { class: "btn", onclick: () => add() }, icon("plus"), "Part"), h("span", { class: "spacer" }), left)),
    [
      ...(t.parts?.length ? [{ label: "One category", run: async () => { await send([]); done(); } }] : []),
      { label: "Save", primary: true, run: async () => {
        const parts = rows.map((r) => ({ category_id: r.sel.value || null, amount: { minor: sign * (toMinor(r.amount.value, cur) ?? 0), currency: cur }, memo: null }));
        if (parts.some((p) => p.amount.minor === 0 || Math.sign(p.amount.minor) !== sign)) { toast("Each part needs an amount", true); return false; }
        await send(parts);
        done();
      } },
    ]);
}

/* Goals: progress is the real balance of the accounts you point them at. */
async function goalsTab(body: HTMLElement, currency: string) {
  const [goals, accts] = await Promise.all([call<any[]>("goals"), call<any[]>("accounts")]);
  const again = () => goalsTab(body, currency);
  const edit = async (g: any | null) => {
    const name = h("input", { value: g?.name ?? "", placeholder: "Emergency fund" }) as HTMLInputElement;
    const target = h("input", { inputmode: "decimal", value: g ? (g.target.minor / 10 ** EXP_OF(g.target.currency)).toFixed(EXP_OF(g.target.currency)) : "" }) as HTMLInputElement;
    const by = h("input", { type: "date", value: g?.by ?? "" }) as HTMLInputElement;
    const cur = g?.target.currency ?? currency;
    const boxes = accts.filter((a) => a.balance.currency === cur && ["chequing", "savings", "cash"].includes(String(a.kind).toLowerCase()))
      .map((a) => ({ a, el: h("input", { type: "checkbox", checked: g?.account_ids.includes(a.id) ?? false }) as HTMLInputElement }));
    await modal(g ? g.name : "New goal", h("div", { class: "grid", style: "gap:8px" },
      h("div", { class: "grid g2" }, field("Name", name), field(`Target (${cur})`, target)), field("By (optional)", by),
      h("div", { class: "small muted" }, "Counts the balance of (cash accounts; investment values move with markets):"),
      ...boxes.map((b) => h("label", { class: "row" }, b.el, h("span", { class: "grow" }, b.a.name), amt(b.a.balance, false)))),
      [...(g ? [{ label: "Delete", run: async () => { await exec("money", { cmd: "delete_goal", id: g.id }); again(); } }] : []),
       { label: "Save", primary: true, run: async () => {
        const m = toMinor(target.value, cur);
        if (!m || m <= 0) { toast("Enter a target", true); return false; }
        await exec("money", { cmd: "save_goal", id: g?.id ?? crypto.randomUUID(), name: name.value, target: { minor: m, currency: cur }, by: by.value || null, account_ids: boxes.filter((b) => b.el.checked).map((b) => b.a.id) });
        again();
      } }]);
  };
  body.replaceChildren(h("div", { style: "display:flex;margin-bottom:12px" }, h("button", { class: "btn primary", onclick: () => edit(null) }, icon("plus"), "Goal")),
    goals.length
      ? h("div", { class: "grid g2" }, ...goals.map((g) => card(g.name, "gift",
          h("div", { class: "row" }, h("b", { class: "amt grow" }, money(g.saved, { whole: true })), h("span", { class: "muted small" }, `of ${money(g.target, { whole: true })}`)),
          bar(g.percent),
          h("div", { class: "small muted", style: "margin-top:6px" }, g.percent >= 100 ? "Reached" : g.per_month ? `${money(g.per_month, { whole: true })} a month to reach it by ${shortDate(g.by)}` : g.by ? `Due ${shortDate(g.by)}` : "No date"),
          h("button", { class: "btn ghost", style: "margin-top:6px", onclick: () => edit(g) }, icon("edit"), "Edit"))))
      : empty("Point a goal at a savings account; its real balance is the progress."));
}

/* Rules: checked top to bottom, first match wins. Preview before running on past lines; every run can be undone. */
async function rulesTab(body: HTMLElement, currency: string) {
  const [d, cats] = await Promise.all([call("txn_rules"), call<any[]>("categories")]);
  const again = () => rulesTab(body, currency);
  const catName = (id: string | null) => cats.find((c) => c.id === id)?.name ?? "";
  const ops: Record<string, string> = { contains: "contains", is: "is", starts: "starts with" };
  const say = (r: any) => {
    const when = [`${r.field === "memo" ? "Memo" : "Payee"} ${ops[r.op]} “${r.value}”`];
    if (r.min_minor != null) when.push(`≥ ${money({ minor: r.min_minor, currency })}`);
    if (r.max_minor != null) when.push(`≤ ${money({ minor: r.max_minor, currency })}`);
    const then = [r.set_category ? catName(r.set_category) : "", r.set_payee ? `“${r.set_payee}”` : ""].filter(Boolean).join(" · ");
    return `${when.join(" · ")} → ${then}`;
  };
  const doRun = async (r: any) => {
    const only = h("input", { type: "checkbox", checked: true }) as HTMLInputElement;
    const list = h("div", { class: "grid", style: "gap:4px;max-height:260px;overflow:auto" });
    const show = async () => {
      const p = await call("rule_preview", { rule: r, only_unset: only.checked });
      list.replaceChildren(h("div", { class: "small" }, h("b", {}, String(p.count)), " lines would change"),
        ...p.sample.map((x: any) => h("div", { class: "row small" }, h("span", { class: "muted" }, shortDate(x.date)), h("span", { class: "grow" }, x.payee ?? ""), h("span", { class: "muted" }, x.category ?? "—"), amt({ minor: x.amount_minor, currency: x.currency }))));
    };
    only.addEventListener("change", show);
    await show();
    await modal("Run on past lines", h("div", { class: "grid", style: "gap:8px" }, h("div", { class: "small" }, say(r)), h("label", { style: "display:flex;gap:6px;align-items:center" }, only, "Only lines with no category"), list),
      [{ label: "Run", primary: true, run: async () => {
        const run_id = crypto.randomUUID();
        const out = await exec("money", { cmd: "apply_rule", id: r.id, run_id, only_unset: only.checked });
        toast(`${out.inserted} changed`, false, { label: "Undo", icon: "x", run: async () => { await exec("money", { cmd: "undo_rule_run", run_id }); toast("Put back"); again(); } });
        again();
      } }]);
  };
  const rows = d.rules.map((r: any, i: number) => {
    const sw = h("input", { type: "checkbox", checked: r.enabled, "aria-label": "On" }) as HTMLInputElement;
    sw.addEventListener("change", async () => { await exec("money", { cmd: "save_rule", rule: { ...r, enabled: sw.checked } }); });
    const move = (to: number) => async () => { await exec("money", { cmd: "move_rule", id: r.id, to }); again(); };
    return h("div", { class: "row" }, h("span", { class: "tag" }, String(r.position)), sw, h("span", { class: "grow small" }, say(r)),
      h("button", { class: "btn icon ghost", title: "Up", "aria-label": "Up", disabled: i === 0, onclick: move(r.position - 1) }, icon("arrowUp")),
      h("button", { class: "btn icon ghost", title: "Down", "aria-label": "Down", disabled: i === d.rules.length - 1, onclick: move(r.position + 1) }, icon("arrowDown")),
      h("button", { class: "btn icon ghost", title: "Run on past lines", "aria-label": "Run", onclick: () => doRun(r) }, icon("refresh")),
      h("button", { class: "btn icon ghost", title: "Edit", "aria-label": "Edit", onclick: () => editRule(r, cats, currency, again) }, icon("edit")),
      h("button", { class: "btn icon ghost", title: "Delete", "aria-label": "Delete", onclick: async () => { await exec("money", { cmd: "delete_rule", id: r.id }); again(); } }, icon("trash")));
  });
  body.replaceChildren(h("div", { class: "grid", style: "gap:14px" },
    card("Your rules", "sliders", h("div", { class: "small muted" }, "Top one wins. New lines get them when imported."),
      ...(rows.length ? rows : [h("div", { class: "small muted" }, "None yet")]),
      h("button", { class: "btn primary", style: "margin-top:8px", onclick: () => editRule(null, cats, currency, again) }, icon("plus"), "Rule")),
    d.learned.length ? card("Names it learned", "tag", ...d.learned.map((m: any) => h("div", { class: "row" }, h("span", { class: "grow small" }, `“${m.pattern}” → ${m.name}${m.category ? ` · ${m.category}` : ""}`),
      h("button", { class: "btn icon ghost", title: "Forget", "aria-label": "Forget", onclick: async () => { await exec("money", { cmd: "remove_merchant_alias", pattern: m.pattern }); again(); } }, icon("x"))))) : null,
    d.runs.length ? card("Recent runs", "clock", ...d.runs.slice(0, 6).map((x: any) => h("div", { class: `row${x.undone ? " muted" : ""}` }, h("span", { class: "grow small" }, `${shortDate(x.at.slice(0, 10))} · ${x.changed} changed`),
      x.undone ? h("span", { class: "small muted" }, "undone") : h("button", { class: "btn ghost", onclick: async () => { await exec("money", { cmd: "undo_rule_run", run_id: x.id }); again(); } }, "Undo")))) : null));
}

async function editRule(r: any, cats: any[], currency: string, done: () => void) {
  const field_ = h("select", {}, h("option", { value: "payee", selected: r?.field !== "memo" }, "Payee"), h("option", { value: "memo", selected: r?.field === "memo" }, "Memo")) as HTMLSelectElement;
  const op = h("select", {}, ...[["contains", "contains"], ["is", "is"], ["starts", "starts with"]].map(([k, l]) => h("option", { value: k, selected: (r?.op ?? "contains") === k }, l))) as HTMLSelectElement;
  const value = h("input", { value: r?.value ?? "", placeholder: "WALMART" }) as HTMLInputElement;
  const min = h("input", { inputmode: "decimal", placeholder: "any", value: r?.min_minor != null ? (r.min_minor / 10 ** EXP_OF(currency)).toFixed(EXP_OF(currency)) : "" }) as HTMLInputElement;
  const max = h("input", { inputmode: "decimal", placeholder: "any", value: r?.max_minor != null ? (r.max_minor / 10 ** EXP_OF(currency)).toFixed(EXP_OF(currency)) : "" }) as HTMLInputElement;
  const cat = h("select", {}, h("option", { value: "" }, "—"), ...cats.map((c) => h("option", { value: c.id, selected: c.id === r?.set_category }, c.name))) as HTMLSelectElement;
  const name = h("input", { value: r?.set_payee ?? "", placeholder: "optional" }) as HTMLInputElement;
  const count = h("div", { class: "small muted" });
  const build = () => ({
    id: r?.id ?? crypto.randomUUID(), position: r?.position ?? 0, field: field_.value, op: op.value, value: value.value,
    min_minor: min.value ? toMinor(min.value, currency) : null, max_minor: max.value ? toMinor(max.value, currency) : null,
    account_id: r?.account_id ?? null, set_category: cat.value || null, set_payee: name.value.trim() || null, enabled: r?.enabled ?? true,
  });
  let t: number | undefined;
  const live = () => { clearTimeout(t); t = window.setTimeout(async () => {
    try { const p = await call("rule_preview", { rule: build(), only_unset: false }); count.replaceChildren(icon("eye"), ` Matches ${p.count} past lines`); } catch { count.textContent = ""; }
  }, 250); };
  [field_, op, value, min, max, cat, name].forEach((e) => e.addEventListener("input", live));
  live();
  await modal(r ? "Edit rule" : "New rule", h("div", { class: "grid", style: "gap:8px" },
    h("div", { class: "grid g2" }, field("When", field_), field("", op)), field("Text", value),
    h("div", { class: "grid g2" }, field("Amount at least", min), field("Amount at most", max)),
    h("div", { class: "grid g2" }, field("Set category", cat), field("Show as", name)), count),
    [{ label: "Save", primary: true, run: async () => { await exec("money", { cmd: "save_rule", rule: build() }); done(); } }]);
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
  const [lines, cats, av] = await Promise.all([call<any[]>("budgets", { month }), call<any[]>("categories"), call("available", { currency })]);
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
  // Budget only the money you have: what's in your accounts vs what's already promised.
  const W = (x: any) => money(x, { whole: true });
  const total = Math.max(1, av.have.minor);
  const have = card("Money you have", "wallet",
    h("div", { class: "row" }, h("span", { class: "grow" }, "In your accounts"), h("b", { class: "amt" }, W(av.have))),
    h("div", { class: "row" }, h("span", { class: "grow muted" }, "Budgets still to spend"), h("div", { style: "width:120px" }, bar((av.budgets_left.minor / total) * 100)), h("span", { class: "amt" }, W(av.budgets_left))),
    h("div", { class: "row" }, h("span", { class: "grow muted" }, "Bills before month end"), h("div", { style: "width:120px" }, bar((av.bills_due.minor / total) * 100)), h("span", { class: "amt" }, W(av.bills_due))),
    h("div", { class: "row", style: "border-top:1px solid var(--line);padding-top:8px" }, h("b", { class: "grow" }, av.free.minor >= 0 ? "Free to plan" : "Planned more than you have"),
      h("b", { class: `amt ${av.free.minor >= 0 ? "in" : "out"}` }, W(av.free))),
    av.set_aside.minor ? h("div", { class: "small muted" }, icon("gift"), ` ${W(av.set_aside)} in goal accounts, kept out`) : null);
  body.replaceChildren(have, h("div", { style: "height:14px" }), h("div", { style: "display:flex;gap:8px;margin-bottom:12px" }, m, h("button", { class: "btn", onclick: set }, icon("plus"), "Budget")),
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
  const r = h("input", { value: "6.99", inputmode: "decimal" });
  const kind = h("select", { "aria-label": "Kind of loan" }, h("option", { value: "per_payment" }, "Loan, card, line of credit"), h("option", { value: "semi_annual" }, "Mortgage (Canada)")) as HTMLSelectElement;
  const pay = h("input", { value: "450", inputmode: "decimal" });
  const extra = h("input", { value: "0", inputmode: "decimal" });
  const out = h("div", {});
  const run = async () => {
    try {
      const [a, b] = await Promise.all([
        call("amortize", { principal: p.value, annual_rate: r.value, payment: pay.value, extra: "0", currency, compounding: kind.value }),
        call("amortize", { principal: p.value, annual_rate: r.value, payment: pay.value, extra: extra.value, currency, compounding: kind.value }),
      ]);
      out.replaceChildren(h("div", { class: "grid g2", style: "margin-top:12px" },
        card("As is", "clock", h("div", { class: "stat" }, `${a.paid_off_after_months} mo`), h("div", { class: "small muted" }, `Interest ${money(a.total_interest, { whole: true })}`)),
        card("With extra", "check", h("div", { class: "stat in" }, `${b.paid_off_after_months} mo`), h("div", { class: "small muted" }, `Saves ${money({ minor: a.total_interest.minor - b.total_interest.minor, currency }, { whole: true })}`))));
    } catch (e) { out.replaceChildren(h("div", { class: "note warn" }, icon("alert"), String(e))); }
  };
  body.replaceChildren(card("Loan payoff", "bank", h("div", { class: "grid g4" }, field("Owing", p), field("Yearly rate %", r), field("Monthly payment", pay), field("Extra each month", extra)),
    h("div", { style: "margin-top:8px" }, field("Kind", kind)),
    h("div", { class: "small muted" }, icon("info"), " Canadian fixed-rate mortgages compound twice a year; cards and loans each month."),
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

/* Match a statement balance, then close that period: lines up to that day stop changing. */
async function reconcile(a: any, done: () => void) {
  const cur = a.balance.currency;
  const day = h("input", { type: "date", value: isoToday() }) as HTMLInputElement;
  const bal = h("input", { inputmode: "decimal", placeholder: "Closing balance on the statement" }) as HTMLInputElement;
  const note = a.locked_through
    ? h("div", { class: "row" }, icon("lock"), h("span", { class: "grow small" }, `Locked through ${shortDate(a.locked_through)}`),
        h("button", { class: "btn", onclick: async () => {
          try { await exec("money", { cmd: "unlock_period", account_id: a.id }); toast("Unlocked. Lines in that period can change again."); done(); (document.querySelector(".modal-back .btn.ghost") as HTMLElement | null)?.click(); } catch (e) { toast(String(e), true); }
        } }, "Unlock"))
    : null;
  await modal(`Reconcile ${a.name}`, h("div", { class: "grid", style: "gap:8px" }, note,
    h("div", { class: "grid g2" }, field("Statement date", day), field(`Balance (${cur})`, bal)),
    h("div", { class: "small muted" }, icon("info"), " For a card, enter what you owe as a negative number.")),
    [{ label: "Reconcile and lock", primary: true, run: async () => {
      const m = toMinor(bal.value, cur);
      if (m === null) { toast("Enter the balance", true); return false; }
      await exec("money", { cmd: "reconcile_and_lock", account_id: a.id, through: day.value, balance: { minor: m, currency: cur } });
      toast(`Matches. Locked through ${shortDate(day.value)}`);
      done();
    } }]);
}

/** On a card or a loan, whether the balance is owed or in your favour (a bare figure doesn't say). */
const LIABILITY = ["credit_card", "line_of_credit", "loan", "mortgage"];
const owes = (a: any) => LIABILITY.includes(String(a.kind).toLowerCase()) && a.balance.minor
  ? h("span", { class: `tag ${a.balance.minor < 0 ? "warn" : "ok"}` }, a.balance.minor < 0 ? "owed" : "in credit")
  : null;

async function accounts(body: HTMLElement) {
  const [list, chg, buf] = await Promise.all([call<any[]>("accounts"), changeCard(), bufferCard()]);
  // One total per currency: never add dollars and taka together.
  const totals = new Map<string, number>();
  for (const x of list) totals.set(x.balance.currency, (totals.get(x.balance.currency) ?? 0) + x.balance.minor);
  const accts = card("Accounts", "bank",
    ...(list.length
      ? list.map((a) => h("div", { class: "row" }, h("span", { class: "grow" }, a.name), h("span", { class: "small muted" }, a.last_activity ? shortDate(a.last_activity) : ""), owes(a), amt(a.balance, false),
          h("button", { class: "btn ghost", title: a.locked_through ? `Reconciled through ${shortDate(a.locked_through)}` : "Reconcile with a statement", "aria-label": "Reconcile",
            style: a.locked_through ? "" : "opacity:.5", onclick: () => reconcile(a, () => accounts(body)) }, icon(a.locked_through ? "lock" : "check"))))
      : [empty("No accounts yet")]),
    ...[...totals].map(([cur, minor]) => h("div", { class: "row", style: "border-top:1px solid var(--line);padding-top:8px" }, h("b", { class: "grow" }, totals.size > 1 ? `Total ${cur}` : "Total"), h("b", { class: "amt" }, money({ minor, currency: cur }, { whole: true })))));
  body.replaceChildren(h("div", { class: "grid g2", style: "align-items:start" }, accts, h("div", { class: "grid", style: "gap:14px" }, chg, buf)));
}
