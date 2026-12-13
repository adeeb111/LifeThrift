// Tax (Canada): refund estimate with pictures of how it's worked out, ways to
// get more back, TFSA/RRSP/FHSA room, and the slips checklist.
import { call, exec } from "../api";
import { buckets, steps, tank, short } from "../charts";
import { busy, card, empty, field, h, icon, isoToday, modal, money, shortDate, tabs, toast, toMinor, uuid } from "../ui";
import { go } from "../main";

let tab = "refund";
let year: number | null = null; // null = the year you're filing for now
const C = (minor: number) => ({ minor, currency: "CAD" });
const $ = (minor: number) => money(C(minor), { whole: true });
const explain = (ic: string, text: string) => h("div", { class: "explain" }, icon(ic), text);

export default async function tax(root: HTMLElement) {
  const body = h("div", {});
  const redo = () => { root.replaceChildren(); tax(root); };
  const now = new Date().getFullYear();
  const pick = h("select", { "aria-label": "Tax year" }, ...[now - 1, now].map((y) => h("option", { value: String(y), selected: y === (year ?? (new Date().getMonth() <= 3 ? now - 1 : now)) }, String(y)))) as HTMLSelectElement;
  pick.addEventListener("change", () => { year = Number(pick.value); redo(); });
  root.append(h("header", { class: "page" }, h("h1", {}, "Tax"), h("span", { class: "tag" }, "Canada · Ontario"), h("div", { class: "spacer" }), pick),
    tabs([["refund", "Refund", "tax"], ["room", "TFSA · RRSP · FHSA", "piggy"], ["slips", "Slips", "list"]], tab, (k) => { tab = k; redo(); }), body);
  body.append(busy());
  try {
    const d = await call("tax_year", year ? { year } : {});
    // Filed already (from the tax software's confirmation email): say so up top.
    const filed = d.filed ? h("div", { class: "note", style: "margin-bottom:12px" }, icon("check"), `${d.year.year} return filed ${d.filed.on}`) : null;
    body.replaceChildren(...(filed ? [filed] : []),tab === "refund" ? refund(d, redo) : tab === "room" ? await room(d, redo) : slips(d, redo));
    body.append(d.year.estimate.year_supported
      ? h("div", { class: "small muted", style: "margin-top:12px" }, `Estimate from ${d.year.estimate.tables_year} CRA and Ontario numbers. Not included: foreign tax credit, spouse, age, tuition, disability and pension amounts, carry-forwards. Not tax advice; your return decides.`)
      : h("div", { class: "note warn", style: "margin-top:12px" }, icon("alert"), `No published numbers for ${d.year.year} in LifeThrift yet (2025 and 2026 only), so no estimate.`));
  } catch (e) { body.replaceChildren(h("div", { class: "note warn" }, icon("alert"), String(e))); }
}

function refund(d: any, redo: () => void): HTMLElement {
  const y = d.year, e = y.estimate;
  const good = e.refund >= 0;
  const deductions = e.total_income - e.net_income;
  const head = h("div", { class: "card" },
    h("div", { class: "plan-head" },
      h("div", {}, h("div", { class: "k" }, `${y.year} return · file by ${shortDate(y.filing_deadline)}`),
        // Without a T4 there's no tax paid or CPP/EI to count: a figure here would only look real.
        y.input.employment
          ? h("div", { class: `big-num ${good ? "good" : "bad"}` }, good ? `+${$(e.refund)} back` : `${$(-e.refund)} to pay`)
          : h("button", { class: "btn primary", style: "margin-top:6px", onclick: () => go("inputs") }, icon("file"), "Add your T4 to see a refund")),
      h("div", { class: "grow" }),
      h("div", {}, h("div", { class: "k" }, "Tax on next $100 of income"), h("b", {}, `$${Math.round(e.marginal_bp / 100)}`)),
      h("div", {}, h("div", { class: "k" }, "Average rate"), h("b", {}, `${(e.average_bp / 100).toFixed(1)}%`))),
    steps([
      { label: "Income", value: e.total_income, kind: "base" },
      { label: "− Deductions", value: deductions, kind: "minus", note: "RRSP, FHSA, union dues, childcare, enhanced CPP" },
      { label: "Taxed on", value: e.taxable_income, kind: "result" },
      { label: "Tax after credits", value: e.total_tax, kind: "result" },
      { label: "Already taken off pay", value: e.paid, kind: "base" },
      { label: good ? "Comes back" : "Still to pay", value: Math.abs(e.refund), kind: good ? "good" : "bad" },
    ]),
    explain("info", "Deductions shrink the income that gets taxed. Credits (donations, medical, CPP/EI) cut the tax itself."),
    ...y.notes.map((n: string) => h("div", { class: "note warn" }, icon("alert"), n)));

  const brackets = card("How brackets work", "chart",
    buckets(d.brackets, e.taxable_income),
    explain("info", "Each slice of income is taxed at its own rate. Moving into a higher bracket only taxes the dollars above the line, so a raise always leaves you with more."));

  const tips = card("Get more back", "piggy",
    d.tips.length ? h("div", {}, ...d.tips.map((t: any) => h("div", { class: `tip${t.urgent ? " urgent" : ""}` }, icon(t.icon),
      h("div", {}, h("div", {}, t.title), h("div", { class: "small muted" }, t.detail)),
      t.value ? h("span", { class: "v" }, `+${$(t.value.minor)}`) : null))) : empty("Nothing to add right now"));

  const rrspRoom = d.rooms.find((r: any) => r.plan === "rrsp" && r.set_up && r.deadline_for === y.year);
  return h("div", { class: "grid" }, head, h("div", { class: "grid g2" }, y.estimate.total_income ? whatIf(y, rrspRoom ? Math.max(0, rrspRoom.available.minor) : null) : null, tips), brackets, slipForm(y, redo));
}

/** Drag to see what an RRSP contribution does to the refund. */
function whatIf(y: any, roomMinor: number | null): HTMLElement {
  // Only room you have is deductible: past it, extra isn't deducted (and over $2,000 costs 1% a month).
  const max = roomMinor === null ? 20000 : Math.floor(roomMinor / 100 / 500) * 500;
  const slider = h("input", { type: "range", min: "0", max: String(max), step: "500", value: "0", "aria-label": "Extra RRSP contribution" }) as HTMLInputElement;
  const out = h("div", { class: "big-num good" }, "+$0");
  const label = h("div", { class: "small muted" }, "Put $0 more in your RRSP");
  let t = 0;
  const run = () => {
    clearTimeout(t);
    t = window.setTimeout(async () => {
      const extra = Number(slider.value) * 100;
      const r = await call("tax_estimate", { input: { ...y.input, rrsp: y.input.rrsp + extra } });
      label.textContent = `Put ${$(extra)} more in your RRSP`;
      out.textContent = `+${$(r.refund - y.estimate.refund)}`;
    }, 120);
  };
  slider.addEventListener("input", run);
  return card("What if", "sliders", label, slider, out, h("div", { class: "small muted" }, "more back on your refund"),
    roomMinor === null ? h("div", { class: "small muted" }, icon("info"), " Add your RRSP limit (Notice of Assessment) to cap this at your room.") : h("div", { class: "small muted" }, `Up to your room: ${$(roomMinor)}`),
    explain("info", "An RRSP contribution is taxed later, when you take it out, often at a lower rate in retirement."));
}

function slipForm(y: any, _redo: () => void): HTMLElement {
  const i = y.input;
  const show: [string, string][] = [["employment", "Pay before tax"], ["tax_paid", "Tax taken off"], ["donations", "Donations"], ["medical", "Medical"], ["rrsp", "RRSP"], ["fhsa", "FHSA"]];
  const auto = new Set(y.filled.map((f: any) => f.field));
  return card("Numbers used", "file",
    h("div", { class: "grid g3" }, ...show.map(([k, l]) => h("div", {}, h("div", { class: "small muted" }, l), h("b", {}, i[k] ? $(i[k]) : "—"), auto.has(k) ? h("span", { class: "tag", style: "margin-left:6px" }, "from records") : null))),
    y.rrsp_carried?.minor > 0 ? h("div", { class: "note warn", style: "margin-top:8px" }, icon("info"), `${$(y.rrsp_carried.minor)} of RRSP contributions is over your deduction limit: not deducted this year, carried forward.`) : null,
    ...(y.unconfirmed?.length ? [h("div", { class: "small muted", style: "margin-top:10px" }, "Found in your records, not counted until you enter them from slips or receipts:"),
      ...y.unconfirmed.map((u: any) => h("div", { class: "row small" }, icon("help"), h("span", { class: "grow" }, u.from), h("b", {}, $(u.amount.minor))))] : []),
    h("button", { class: "btn", style: "margin-top:10px", onclick: () => go("inputs") }, icon("edit"), "Edit in My numbers"));
}

const PLAN: Record<string, [string, string]> = { tfsa: ["TFSA", "shield"], rrsp: ["RRSP", "sunset"], fhsa: ["FHSA", "house"] };

async function room(d: any, redo: () => void): Promise<HTMLElement> {
  const sugg: any[] = await call("tax_suggestions");
  const cards = d.rooms.map((r: any) => {
    const [name, ic] = PLAN[r.plan];
    if (!r.set_up) return card(name, ic, ...r.notes.map((n: string) => h("div", { class: "small muted" }, n)), setup(r.plan, redo));
    const over = r.available.minor < 0 ? -r.available.minor : 0;
    const left = Math.max(r.available.minor, 0);
    return card(name, ic,
      h("div", { class: "plan-head" },
        h("div", {}, h("div", { class: "k" }, over ? "Over the limit" : "Room left"), h("div", { class: `big-num ${over ? "bad" : ""}` }, $(over || left))),
        h("div", { class: "grow" }),
        h("div", {}, h("div", { class: "k" }, "In this year"), h("b", {}, $(r.this_year_in.minor))),
        r.next_jan ? h("div", {}, h("div", { class: "k" }, "Jan 1 adds"), h("b", {}, `+${$(r.next_jan.minor)}`)) : null,
        r.deadline ? h("div", {}, h("div", { class: "k" }, `Counts for ${r.deadline_for} until`), h("b", {}, shortDate(r.deadline))) : null),
      tank(r.this_year_in.minor, left, over, `${name} room`),
      r.over_by.minor ? h("div", { class: "note warn" }, icon("alert"), `About ${$(r.penalty_per_month.minor)} a month in penalty until fixed.`) : null,
      r.lifetime_used ? h("div", { class: "small muted" }, `Lifetime ${$(r.lifetime_used.minor)} of $40,000`) : null,
      ...r.notes.map((n: string) => h("div", { class: "small muted" }, n)),
      h("div", { class: "small muted" }, `Starts from ${r.source === "estimate" ? "an estimate" : r.source === "noa" ? "your notice of assessment" : "CRA My Account"} (${r.start_year}). `,
        h("a", { href: "#", onclick: (e: Event) => { e.preventDefault(); go("inputs"); } }, "Change")),
      h("button", { class: "btn ghost", onclick: () => addFlow(r.plan, redo) }, icon("plus"), "Add a contribution"));
  });
  const ask = sugg.length ? card("Did this go into a plan?", "piggy",
    explain("info", "Only real contributions use room. Interest and growth inside the account don't."),
    ...sugg.slice(0, 8).map((s: any) => h("div", { class: "row" },
      h("div", { class: "grow" }, h("div", {}, `${s.kind === "contribution" ? "Into" : "Out of"} ${PLAN[s.plan][0]} · ${$(s.amount.minor)}`), h("div", { class: "small muted" }, `${shortDate(s.on)} · ${s.account} · ${s.text}`)),
      h("button", { class: "btn", onclick: async () => { await exec("tax", { cmd: "add_flow", flow: { id: uuid(), plan: s.plan, on: s.on, amount: s.amount, kind: s.kind, txn_id: s.txn_id, note: null } }); redo(); } }, icon("check"), "Yes"),
      h("button", { class: "btn ghost", onclick: async () => { await exec("tax", { cmd: "ignore_txn", txn_id: s.txn_id }); redo(); } }, icon("x"), "No")))) : null;
  return h("div", { class: "grid" }, ask, h("div", { class: "grid g3" }, ...cards),
    explain("info", "TFSA: growth is never taxed; withdrawals come back as room next Jan 1. RRSP: lowers tax now, taxed when taken out. FHSA: both, for a first home."));
}

function setup(_plan: string, _redo: () => void): HTMLElement {
  return h("button", { class: "btn primary", onclick: () => go("inputs") }, icon("edit"), "Add in My numbers");
}

async function addFlow(plan: string, redo: () => void) {
  const date = h("input", { type: "date", value: isoToday() }) as HTMLInputElement;
  const amount = h("input", { inputmode: "decimal", placeholder: "0.00" }) as HTMLInputElement;
  const kind = h("select", {}, h("option", { value: "contribution" }, "Put in"), h("option", { value: "withdrawal" }, "Took out"),
    plan === "fhsa" ? h("option", { value: "transfer_in" }, "Moved in from RRSP") : null, plan === "fhsa" ? h("option", { value: "qualifying_withdrawal" }, "Took out to buy a home") : null) as HTMLSelectElement;
  await modal(`${PLAN[plan][0]}`, h("div", { class: "grid g3" }, field("Date", date), field("Amount", amount), field("What", kind)), [{ label: "Add", primary: true, run: async () => {
    const a = toMinor(amount.value);
    if (!a) { toast("Enter an amount", true); return false; }
    try { await exec("tax", { cmd: "add_flow", flow: { id: uuid(), plan, on: date.value, amount: C(a), kind: kind.value, txn_id: null, note: null } }); redo(); } catch (e) { toast(String(e), true); return false; }
  } }]);
}

function slips(d: any, redo: () => void): HTMLElement {
  const y = d.year;
  const got = y.slips.filter((s: any) => s.received).length;
  const list = card(`Slips for ${y.year}`, "list",
    h("div", { class: "small muted" }, `${got} of ${y.slips.length} in. Most arrive by the end of February; RRSP receipts by mid-March.`),
    y.slips.length ? h("div", {}, ...y.slips.map((s: any) => {
      const box = h("input", { type: "checkbox", checked: s.received, "aria-label": `${s.slip} received` }) as HTMLInputElement;
      box.addEventListener("change", async () => { await exec("tax", { cmd: "mark_slip", year: y.year, slip: s.slip, issuer: s.issuer, received: box.checked, amount: null }); redo(); });
      return h("label", { class: "row" }, box, h("b", {}, s.slip), h("span", { class: "grow" }, s.issuer === "—" ? "" : s.issuer), h("span", { class: "small muted" }, s.why));
    })) : empty("Nothing expected yet"));
  const c = y.capital;
  const gains = card("Investment sales", "trendUp",
    c.sales ? h("div", {},
      h("div", { class: "plan-head" },
        h("div", {}, h("div", { class: "k" }, "Gains"), h("b", {}, $(c.gains.minor))),
        h("div", {}, h("div", { class: "k" }, "Losses"), h("b", {}, $(c.losses.minor))),
        h("div", {}, h("div", { class: "k" }, "Taxed (half of net)"), h("b", {}, $(Math.max(0, c.gains.minor + c.losses.minor) / 2))),
        c.denied.minor ? h("div", {}, h("div", { class: "k" }, "Loss denied (30-day rule)"), h("b", {}, $(c.denied.minor))) : null),
      h("table", {}, h("thead", {}, h("tr", {}, h("th", {}, "Date"), h("th", {}, "Symbol"), h("th", { class: "r" }, "Sold for"), h("th", { class: "r" }, "Cost"), h("th", { class: "r" }, "Gain"))),
        h("tbody", {}, ...y.sales.slice(0, 30).map((s: any) => h("tr", {}, h("td", {}, shortDate(s.date)), h("td", {}, s.symbol), h("td", { class: "r" }, short(s.proceeds_cad.minor)), h("td", { class: "r" }, short(s.acb_cad.minor)), h("td", { class: "r" }, short(s.gain_cad.minor))))))) : empty("No sales in taxable accounts"),
    explain("info", "Only half of a capital gain is taxed. Sales inside a TFSA, RRSP or FHSA aren't reported."),
    y.t1135 ? h("div", { class: "note warn" }, icon("alert"), `Foreign shares cost ${$(y.foreign_cost.minor)}: form T1135 is required.`) : null);
  return h("div", { class: "grid g2" }, list, gains);
}
