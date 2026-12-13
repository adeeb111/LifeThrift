import { call, exec } from "../api";
import { amt, busy, card, empty, field, h, icon, isoToday, modal, money, shortDate, tabs, toast, toMinor, EXP_OF } from "../ui";

let tab = "dates";

export default async function household(root: HTMLElement) {
  const redo = () => { root.replaceChildren(); household(root); };
  root.append(h("header", { class: "page" }, h("h1", {}, "Home items"), h("div", { class: "spacer" }),
    h("button", { class: "btn", onclick: () => addAsset(redo) }, icon("car"), "Thing you own"),
    h("button", { class: "btn primary", onclick: () => addDate(redo) }, icon("calendar"), "Date to remember")));
  root.append(tabs([["dates", "Dates", "calendar"], ["things", "Things", "car"]], tab, (k) => { tab = k; redo(); }));
  const body = h("div", {}, busy());
  root.append(body);
  await ({ dates: () => dates(body, redo), things: () => things(body, redo) } as Record<string, () => Promise<void>>)[tab]();
}

async function dates(body: HTMLElement, redo: () => void) {
  const rows: any[] = await call("deadlines", { days: 400 });
  body.replaceChildren(rows.length
    ? card("Coming up", "calendar", ...rows.map((d) => h("div", { class: "row" },
        h("span", { class: `tag${d.days_left <= 7 ? " warn" : ""}` }, d.days_left < 0 ? "late" : d.days_left === 0 ? "today" : `${d.days_left}d`),
        h("span", { class: "tag" }, d.kind.replace(/_/g, " ")), h("span", { class: "grow" }, d.title), h("span", { class: "small muted" }, shortDate(d.due_on)),
        d.amount ? amt({ ...d.amount, minor: -d.amount.minor }) : null,
        // Tax dates and renewals come from elsewhere; only your own reminders can be ticked off here.
        /^(tax-|renew-)/.test(d.id) ? null : scheduled(d, redo))))
    : empty("Add renewals, warranties and bills so nothing sneaks up"));
}

/* Your own reminders: paid (record it), later (this time only), skip, or just done. */
function scheduled(d: any, redo: () => void): HTMLElement {
  const run = async (f: () => Promise<unknown>, msg: string) => { try { await f(); toast(msg); redo(); } catch (e) { toast(String(e), true); } };
  const btn = (ic: string, title: string, onclick: () => void) => h("button", { class: "btn icon ghost", title, "aria-label": title, onclick }, icon(ic));
  return h("span", { style: "display:flex;gap:2px" },
    d.amount ? btn("plus", "Paid: record it", () => enterBill(d, redo)) : null,
    btn("clock", "Later", async () => {
      const to = h("input", { type: "date", value: d.due_on }) as HTMLInputElement;
      await modal(`Move ${d.title}`, field("New date (this time only)", to), [{ label: "Move", primary: true, run: () => run(() => exec("household", { cmd: "postpone_obligation", id: d.id, to: to.value }), `Moved to ${shortDate(to.value)}`) }]);
    }),
    btn("x", "Skip this one", () => run(() => exec("household", { cmd: "skip_obligation", id: d.id }), "Skipped")),
    btn("check", "Done", () => run(() => exec("household", { cmd: "complete_obligation", id: d.id }), "Done")));
}

async function enterBill(d: any, redo: () => void) {
  const accts: any[] = (await call<any[]>("accounts")).filter((a) => a.balance.currency === d.amount.currency);
  if (!accts.length) return toast(`Add a ${d.amount.currency} account first`, true);
  const a = h("select", {}, ...accts.map((x) => h("option", { value: x.id }, x.name))) as HTMLSelectElement;
  const on = h("input", { type: "date", value: isoToday() }) as HTMLInputElement;
  const value = h("input", { inputmode: "decimal", value: (Math.abs(d.amount.minor) / 10 ** EXP_OF(d.amount.currency)).toFixed(EXP_OF(d.amount.currency)) }) as HTMLInputElement;
  await modal(`Paid ${d.title}`, h("div", { class: "grid g2" }, field("From", a), field("On", on), field("Amount", value)),
    [{ label: "Record", primary: true, run: async () => {
      const m = toMinor(value.value, d.amount.currency);
      if (!m || m <= 0) { toast("Enter what you paid", true); return false; }
      const r = await call("bill_enter", { id: d.id, account_id: a.value, on: on.value, amount: { minor: m, currency: d.amount.currency } });
      toast(r.entered ? "Recorded. Next one is on your list." : "That payment is already in the account. Next one is on your list.");
      redo();
    } }]);
}

async function addDate(done: () => void) {
  const title = h("input", { placeholder: "Car insurance renewal" });
  const kind = h("select", {}, ...["bill", "renewal", "warranty", "return_window", "tax", "other"].map((k) => h("option", { value: k }, k.replace("_", " "))));
  const due = h("input", { type: "date", value: isoToday() });
  const rep = h("select", {}, h("option", { value: "" }, "Once"), ...["weekly", "biweekly", "monthly", "quarterly", "yearly"].map((r) => h("option", { value: r }, r)));
  const value = h("input", { placeholder: "optional", inputmode: "decimal" });
  const cats: any[] = await call("categories");
  // A bill's category stops "money you have" counting it twice when that category has a budget.
  const cat = h("select", {}, h("option", { value: "" }, "—"), ...cats.filter((c) => c.kind === "expense").map((c) => h("option", { value: c.id }, c.name))) as HTMLSelectElement;
  await modal("Date to remember", h("div", { class: "grid g2" }, field("What", title), field("Kind", kind), field("Due", due), field("Repeats", rep), field("Amount", value), field("Category (bills)", cat)),
    [{ label: "Save", primary: true, run: async () => {
      if (!title.value.trim()) { toast("Name it", true); return false; }
      const cur = (await call("settings_get")).currency ?? "CAD";
      const m = value.value ? toMinor(value.value, cur) : null;
      if (value.value && m === null) { toast("Amount: type a number like 42.50", true); return false; }
      await exec("household", { cmd: "add_obligation", obligation: { id: crypto.randomUUID(), title: title.value.trim(), kind: kind.value, due_on: due.value, recurrence: rep.value || null,
        amount: m !== null ? { minor: Math.abs(m), currency: cur } : null, linked_asset: null, document_id: null, source_clause: null, category_id: cat.value || null } });
      done();
    } }]);
}

async function things(body: HTMLElement, redo: () => void) {
  const [assets, cats] = await Promise.all([call<any[]>("assets"), call<any[]>("categories")]);
  const rows = await Promise.all(assets.map(async (a) => ({ a, c: await call("ownership_cost", { asset_id: a.id }).catch(() => null) })));
  const value = async (a: any) => {
    const v = h("input", { inputmode: "decimal" });
    const d = h("input", { type: "date", value: isoToday() });
    await modal(`Value of ${a.name}`, h("div", { class: "grid g2" }, field("Worth now", v), field("As of", d)), [{ label: "Save", primary: true, run: async () => {
      const m = toMinor(v.value, a.currency);
      if (m === null) { toast("Enter a value", true); return false; }
      await exec("household", { cmd: "add_valuation", id: crypto.randomUUID(), asset_id: a.id, valued_on: d.value, value: { minor: m, currency: a.currency }, source: "you" });
      redo();
    } }]);
  };
  void cats;
  body.replaceChildren(rows.length
    ? h("div", { class: "grid g2" }, ...rows.map(({ a, c }) => card(a.name, a.kind === "vehicle" ? "car" : "house",
        c ? h("div", {}, h("div", { class: "stat" }, money(c.per_month, { whole: true }), h("span", { class: "small muted" }, " / month to own")),
          h("div", { class: "small muted" }, `Spending ${money(c.spending, { whole: true })} · value lost ${money(c.depreciation, { whole: true })} · ${c.months} months`)) : null,
        h("button", { class: "btn ghost", onclick: () => value(a) }, icon("plus"), "Update value"))))
    : empty("Add your car or home to see what it really costs per month"));
}

async function addAsset(done: () => void) {
  const cats: any[] = await call("categories");
  const name = h("input", { placeholder: "2024 Corolla" });
  const kind = h("select", {}, ...["vehicle", "home", "appliance", "electronics", "other", "liability"].map((k) => h("option", { value: k }, k)));
  const since = h("input", { type: "date", value: isoToday() });
  const picks = cats.filter((c) => c.kind === "expense").map((c) => ({ c, box: h("input", { type: "checkbox", checked: ["Car", "Insurance", "Transport"].includes(c.name) }) }));
  await modal("Thing you own", h("div", { class: "grid", style: "gap:10px" }, h("div", { class: "grid g3" }, field("Name", name), field("Kind", kind), field("Owned since", since)),
    h("div", { class: "small muted" }, "Count spending from:"), h("div", { class: "grid g3" }, ...picks.map((p) => h("label", { style: "display:flex;gap:6px" }, p.box, p.c.name)))),
    [{ label: "Save", primary: true, run: async () => {
      if (!name.value.trim()) { toast("Name it", true); return false; }
      const details = { since: since.value, category_ids: picks.filter((p) => p.box.checked).map((p) => p.c.id) };
      await exec("household", { cmd: "add_asset", id: crypto.randomUUID(), name: name.value.trim(), kind: kind.value, currency: (await call("settings_get")).currency ?? "CAD", details_json: JSON.stringify(details) });
      done();
    } }]);
}
