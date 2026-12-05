// My numbers: everything LifeThrift can't read from your files, in one place.
// Change what you like, press Recalculate once, and see what moved.
import { call } from "../api";
import { card, h, icon, money, shortDate, toast, toMinor } from "../ui";
import { go } from "../main";

type Field = { group: string; key: string; label: string; kind: "money" | "num" | "year" | "select"; value: string; placeholder?: string; hint?: string; checked?: string | null; stale?: boolean; options?: string[]; save: (raw: string) => boolean | void };

let CUR = "CAD";
const $ = (minor: number) => money({ minor, currency: CUR }, { whole: true });
const dollars = (minor: number | null | undefined) => (minor === null || minor === undefined ? "" : (minor / 100).toFixed(2).replace(/\.00$/, ""));

export default async function inputs(root: HTMLElement) {
  CUR = (await call("settings_get").catch(() => null))?.currency ?? "CAD";
  const d = await call("inputs");
  const year: number = d.tax_year;
  const A = new Map<string, any>(d.assumptions.map((a: any) => [a.key, a]));
  const ret = d.return ?? {};
  const filled = new Map<string, any>(d.filled.map((f: any) => [f.field, f]));
  const st = d.settings ?? {};
  const rooms = d.rooms ?? {};

  // What changed, keyed by where it gets saved.
  const changes: { assumptions: Record<string, string>; settings: Record<string, string>; rooms: Record<string, any>; return: Record<string, number | boolean | null>; names: Record<string, string>; owners: Record<string, string> } = { assumptions: {}, settings: {}, rooms: {}, return: {}, names: {}, owners: {} };
  const fields: Field[] = [];
  const assume = (group: string, key: string, kind: Field["kind"] = "num") => {
    const a = A.get(key);
    if (!a) return;
    fields.push({ group, key, label: `${a.label}${a.unit ? ` (${a.unit})` : ""}`, kind, value: a.value === null || a.value === undefined ? "" : String(a.value), hint: a.hint, checked: a.checked_on, stale: a.stale && !!a.hint, save: (raw) => { changes.assumptions[key] = raw.trim(); } });
  };
  const setting = (group: string, key: string, label: string, kind: Field["kind"], hint: string, options?: string[]) =>
    fields.push({ group, key, label, kind, value: kind === "money" ? dollars(st[key] ? Number(st[key]) : null) : st[key] ?? (kind === "select" ? options?.[0] ?? "" : ""), hint, options, save: (raw) => {
      if (kind !== "money") { changes.settings[key] = raw.trim(); return; }
      const m = raw.trim() ? toMinor(raw) : 0;
      if (m === null) return false;
      changes.settings[key] = String(m);
    } });
  const slip = (key: string, label: string, where: string) => {
    const auto = filled.get(key);
    fields.push({ group: "slips", key, label, kind: "money", value: dollars(ret[key]), placeholder: auto ? dollars(auto.amount.minor) : "0", hint: auto ? `Empty = ${$(auto.amount.minor)} from ${auto.from}` : where, save: (raw) => {
      // Empty means "use the number found in your files"; text that isn't a number is refused, never saved as empty.
      if (!raw.trim()) { changes.return[key] = null; return; }
      const m = toMinor(raw);
      if (m === null) return false;
      changes.return[key] = m;
    } });
  };
  const room = (plan: string, label: string, where: string, withUnused = false) => {
    const r = rooms[plan];
    const set = (part: string) => (raw: string) => {
      const v = part === "year" ? Number(raw) : raw.trim() ? toMinor(raw) : 0;
      if (v === null || !Number.isFinite(v)) return false;
      const cur = changes.rooms[plan] ?? { year: r?.year ?? new Date().getFullYear(), room: r?.room ?? 0, unused: r?.unused ?? 0 };
      cur[part] = v;
      changes.rooms[plan] = cur;
    };
    fields.push({ group: "room", key: `${plan}.room`, label, kind: "money", value: dollars(r?.room), hint: where, save: set("room") });
    if (withUnused) fields.push({ group: "room", key: `${plan}.unused`, label: "Unused RRSP contributions", kind: "money", value: dollars(r?.unused), hint: "Same notice", save: set("unused") });
    fields.push({ group: "room", key: `${plan}.year`, label: "…for year", kind: "year", value: String(r?.year ?? new Date().getFullYear()), save: set("year") });
  };

  assume("you", "birth_year", "year");
  setting("you", "province", "Province", "select", "Only Ontario is calculated so far", ["ON", "BC", "AB", "SK", "MB", "QC", "NB", "NS", "PE", "NL", "YT", "NT", "NU"]);
  assume("you", "retire_age");
  assume("you", "life_age");
  assume("you", "retire_spend");
  const names = d.names ?? {};
  fields.push({ group: "people", key: "name.me", label: "Your name", kind: "num", value: names.me ?? "", hint: "Shown instead of \u201cMe\u201d", save: (raw) => { changes.names.me = raw.trim(); } });
  fields.push({ group: "people", key: "name.partner", label: "Partner's name", kind: "num", value: names.partner ?? "", hint: "Leave empty if it's just you", save: (raw) => { changes.names.partner = raw.trim(); } });
  for (const a of d.accounts ?? []) {
    fields.push({ group: "people", key: `owner.${a.id}`, label: a.name, kind: "select", value: a.owner ?? "", options: ["", "me", "partner", "shared"], hint: "Whose account", save: (raw) => { changes.owners[a.id] = raw; } });
  }
  assume("pensions", "cpp_monthly");
  assume("pensions", "oas_monthly");
  slip("employment", "Pay before tax", "T4 box 14");
  slip("tax_paid", "Tax taken off", "T4 box 22");
  slip("cpp", "CPP", "T4 box 16");
  slip("cpp2", "CPP2", "T4 box 16A");
  slip("ei", "EI", "T4 box 18");
  slip("union_dues", "Union dues", "T4 box 44");
  slip("donations", "Donations", "Official receipts");
  slip("medical", "Medical", "Receipts");
  slip("childcare", "Childcare", "Receipts");
  slip("rrsp", "RRSP", "Contribution receipts");
  slip("fhsa", "FHSA", "T4FHSA");
  slip("interest", "Interest", "T5");
  slip("eligible_dividends", "Eligible dividends (actual, not grossed up)", "T5 box 24 / T3 box 49");
  slip("other_dividends", "Other dividends (actual)", "T5 box 10 / T3 box 23");
  slip("spouse_net_income", "Spouse's net income", "Their return, line 23600 (for the Ontario LIFT credit)");
  fields.push({ group: "slips", key: "children", label: "Children 18 or under", kind: "select", value: String(ret.children ?? 0), options: ["0", "1", "2", "3", "4", "5", "6"], hint: "Ontario tax reduction",
    save: (raw) => { changes.return.children = Number(raw) || 0; } });
  fields.push({ group: "slips", key: "first_home", label: "Bought your first home this year", kind: "select", value: ret.first_home ? "yes" : "", options: ["", "yes"], hint: "$10,000 home buyers' amount (can be shared with a spouse)",
    save: (raw) => { changes.return.first_home = raw === "yes"; } });
  room("tfsa", "TFSA room on Jan 1", "CRA My Account → TFSA");
  room("rrsp", "RRSP deduction limit", "Notice of Assessment", true);
  room("fhsa", "FHSA participation room", "Notice of Assessment");
  setting("room", "tfsa_eligible_since", "No TFSA number? Year you turned 18 / moved here", "year", "We estimate from that");
  setting("room", "fhsa_opened", "Year you opened your first FHSA", "year", "");
  setting("room", "rrsp_income", `Earned income in ${d.income_year}`, "money", "For next year's RRSP room (18%)");
  setting("room", "rrsp_pa", `Pension adjustment ${d.income_year}`, "money", "T4 box 52, if you have a work pension");
  for (const k of ["inflation", "return_low", "return_mid", "return_high", "volatility", "salary_growth", "mortgage_rate", "savings_rate", "loc_rate", "withdraw_rate", "ref_bdt", "ref_inr"]) assume("rates", k);

  const GROUPS: [string, string, string, string][] = [
    ["you", "About you", "users", "Used by retirement and tax"],
    ["people", "Yours, theirs, shared", "users", "Splits spending by person"],
    ["pensions", "Government pensions", "sunset", "Monthly, from 65"],
    ["slips", `${year} slips`, "file", "Leave empty to use what LifeThrift found"],
    ["room", "TFSA · RRSP · FHSA", "piggy", "From CRA My Account or your notice"],
    ["rates", "Rates", "sliders", "These change; tick when you've checked"],
  ];
  const dirty = new Set<string>();
  const count = h("span", { class: "small muted" }, "No changes");
  const btn = h("button", { class: "btn primary", disabled: true, onclick: () => recalc() }, icon("refresh"), "Recalculate") as HTMLButtonElement;
  const result = h("div", {});
  const mark = (k: string) => { dirty.add(k); count.textContent = `${dirty.size} change${dirty.size > 1 ? "s" : ""}`; btn.disabled = false; };

  const input = (f: Field) => {
    const el = f.kind === "select"
      ? h("select", {}, ...(f.options ?? []).map((o) => h("option", { value: o, selected: o === f.value }, o === "" ? "—" : o === "me" ? (names.me || "Me") : o === "partner" ? (names.partner || "Partner") : o === "shared" ? "Shared" : o))) as HTMLSelectElement
      : h("input", { value: f.value, inputmode: f.key.startsWith("name.") ? "text" : f.kind === "year" ? "numeric" : "decimal", placeholder: f.placeholder ?? (f.kind === "money" ? "0" : "") }) as HTMLInputElement;
    const fire = () => {
      if (f.save(el.value) === false) {
        el.classList.add("bad"); el.setAttribute("aria-invalid", "true");
        toast(`${f.label}: type a number like 1234.56`, true);
        return;
      }
      el.classList.remove("bad"); el.removeAttribute("aria-invalid");
      el.classList.add("changed"); mark(f.key);
    };
    el.addEventListener("change", fire);
    return el;
  };
  const row = (f: Field) => {
    const tick = f.checked !== undefined && f.hint
      ? (f.checked && !f.stale ? h("span", { class: "tag", title: "Last checked" }, icon("check"), shortDate(f.checked))
        : h("button", { class: "btn ghost", title: "Same value, checked today", onclick: (e: Event) => { f.save(f.value); mark(f.key); (e.currentTarget as HTMLElement).replaceWith(h("span", { class: "tag" }, icon("check"), "today")); } }, icon("clock"), f.checked ? "re-check" : "check"))
      : h("span", {});
    return h("div", { class: `assume${f.stale ? " stale" : ""}` },
      h("div", {}, h("div", {}, f.label), f.hint ? h("div", { class: "small muted" }, f.hint) : null),
      input(f), tick);
  };

  root.append(
    h("header", { class: "page" }, h("h1", {}, "My numbers"), h("div", { class: "spacer" })),
    h("div", { class: "small muted", style: "margin:-6px 0 12px" }, "Everything LifeThrift can't read from your files. Change anything, then Recalculate once."),
    h("div", { class: "grid g2" }, ...GROUPS.map(([g, title, ic, sub]) => card(title, ic, h("div", { class: "small muted", style: "margin-bottom:4px" }, sub), ...fields.filter((f) => f.group === g).map(row)))),
    h("div", { class: "recalc-bar" }, icon("sliders"), count, h("div", { style: "flex:1" }), btn),
    result);

  async function snapshot() {
    const [t, r] = await Promise.all([call("tax_year").catch(() => null), call("retirement").catch(() => null)]);
    return {
      refund: t?.year?.estimate?.refund as number | undefined,
      rooms: Object.fromEntries((t?.rooms ?? []).filter((x: any) => x.set_up).map((x: any) => [x.plan, x.available.minor])),
      track: r?.plan?.on_track_pct as number | undefined,
      need: r?.plan?.monthly_needed as number | undefined,
      tips: t?.tips?.filter((x: any) => x.value).reduce((a: number, x: any) => a + x.value.minor, 0) as number | undefined,
    };
  }

  async function recalc() {
    btn.disabled = true;
    const before = await snapshot();
    try {
      await call("inputs_save", { ...changes, names: Object.keys(changes.names).length ? changes.names : null, owners: Object.keys(changes.owners).length ? changes.owners : null, tax_year: Object.keys(changes.return).length ? year : null });
    } catch (e) { toast(String(e), true); btn.disabled = false; return; }
    const after = await snapshot();
    const line = (ic: string, label: string, a: string, b: string, page: string) => h("div", { class: `row click${a === b ? " muted" : ""}`, onclick: () => go(page) },
      icon(ic), h("span", { class: "grow" }, label), a === b ? h("span", {}, `${b} · no change`) : h("span", {}, h("span", { class: "muted" }, a), " → ", h("b", { style: "color:var(--accent)" }, b)));
    const items = [
      after.refund !== undefined ? line("tax", "Refund estimate", before.refund === undefined ? "—" : $(before.refund), $(after.refund), "tax") : null,
      after.tips !== undefined ? line("piggy", "Could get back with tips", before.tips === undefined ? "—" : $(before.tips), $(after.tips), "tax") : null,
      ...Object.keys(after.rooms).map((p) => line("shield", `${p.toUpperCase()} room left`, before.rooms[p] === undefined ? "—" : $(before.rooms[p]), $(after.rooms[p]), "tax")),
      after.track !== undefined ? line("sunset", "Retirement on track", before.track === undefined ? "—" : `${before.track}%`, `${after.track}%`, "plan") : null,
    ].filter(Boolean) as HTMLElement[];
    items.sort((x, y) => Number(x.classList.contains("muted")) - Number(y.classList.contains("muted")));
    result.replaceChildren(card("Recalculated", "check", ...(items.length ? items : [h("div", { class: "small muted" }, "Saved.")])));
    toast("Recalculated everywhere");
    result.scrollIntoView({ behavior: "smooth", block: "nearest" });
    // Start fresh from what's saved, keeping the result on screen.
    for (const k of Object.keys(changes) as (keyof typeof changes)[]) changes[k] = {} as any;
    dirty.clear(); count.textContent = "Saved";
    root.querySelectorAll(".changed").forEach((e) => e.classList.remove("changed"));
  }
}
