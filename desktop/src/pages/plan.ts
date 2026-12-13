// What-ifs. Every input is a stated assumption; answers are ranges, not predictions.
import { call, exec } from "../api";
import { lifePath, ring } from "../charts";
import { go } from "../main";
import { bar, card, field, h, icon, modal, money, toast, toMinor } from "../ui";

// Main currency, set when the page loads (retirement sums are in it).
let CUR = "CAD";
const $ = (v: number) => money({ minor: v, currency: CUR }, { whole: true });

export default async function plan(root: HTMLElement) {
  CUR = (await call("settings_get").catch(() => null))?.currency ?? "CAD";
  const items: any[] = await call("assumptions");
  const g = (k: string) => items.find((i) => i.key === k)?.value;
  root.append(h("header", { class: "page" }, h("h1", {}, "Retirement")),
    await retirement(items, () => { root.replaceChildren(); plan(root); }),
    h("div", { class: "grid g2", style: "margin-top:14px" }, ...whatIfs(await seed())),
    assumptionsCard(items, () => { root.replaceChildren(); plan(root); }),
    h("div", { class: "small muted", style: "margin-top:12px" }, `Uses your numbers: ${g("inflation")}% inflation, ${g("return_low")}% / ${g("return_mid")}% / ${g("return_high")}% returns after fees. Not financial advice.`));
}

/** Retirement: one picture, one answer (chance your money lasts), and life
 *  events you can try on top of your plan. */
const EVENTS: [string, string, string, number, number, number][] = [
  // kind, label, icon, one-time ($), monthly change ($), years
  ["home", "Buy a home", "house", 80000, 0, 0],
  ["baby", "Baby", "users", 5000, -600, 18],
  ["car", "New car", "car", 35000, 0, 0],
  ["trip", "Long trip home", "globe", 8000, 0, 0],
  ["sabbatical", "Year off", "sunset", 0, -2500, 1],
  ["wedding", "Wedding", "heart", 25000, 0, 0],
  ["inheritance", "Windfall", "gift", -50000, 0, 0],
];

async function retirement(_items: any[], _redo: () => void): Promise<HTMLElement> {
  const r = await call("retirement");
  if (r.needs) {
    return card("Retirement", "sunset", h("div", { class: "small muted" }, "Add your birth year to see if you're on track. Everything else starts from your own records."),
      h("button", { class: "btn primary", onclick: () => go("inputs") }, icon("edit"), "Add in My numbers"));
  }
  const i0 = r.input;
  let events: any[] = [];
  const out = h("div", {});
  const chips = h("div", { class: "chips" });
  const saving = h("input", { type: "range", min: "0", max: String(Math.max(300000, i0.monthly_saving * 3)), step: "5000", value: String(i0.monthly_saving), "aria-label": "Monthly saving" }) as HTMLInputElement;
  const age = h("input", { type: "range", min: String(Math.min(i0.retire_age, Math.max(i0.age + 1, 50))), max: String(Math.max(75, i0.retire_age, i0.age + 1)), step: "1", value: String(i0.retire_age), "aria-label": "Retirement age" }) as HTMLInputElement;
  const ageLabel = h("span", {}, `Retire at ${i0.retire_age}`);

  const draw = (x: any) => {
    const pl = x.plan, inp = x.input, c = x.chance, w = x.with;
    const pct = w ? w.chance.success_pct : c.success_pct;
    const good = pct >= 80;
    const fan = c.fan.map((b: any) => ({ age: b.age, low: b.p10, mid: b.p50, high: b.p90 }));
    out.replaceChildren(
      h("div", { class: "plan-head" },
        ring(pct, "Chance your money lasts", !good),
        h("div", {}, h("div", { class: "k" }, "Chance your money lasts"), h("div", { class: `big-num ${good ? "good" : "bad"}` }, `${pct}%`),
          w ? h("div", { class: "small muted" }, `was ${c.success_pct}% without these events`) : h("div", { class: "small muted" }, `to age ${inp.life_age}, in ${c.trials.toLocaleString()} market paths`)),
        h("div", {}, h("div", { class: "k" }, `At ${inp.retire_age} you'd likely have`), h("div", { class: "big-num" }, $(fan[Math.min(fan.length - 1, inp.retire_age - inp.age)].mid))),
        h("div", {}, h("div", { class: "k" }, "You'd need"), h("div", { class: "big-num" }, $(pl.need)), h("div", { class: "small muted" }, `to spend ${$(inp.spend)}/mo`))),
      lifePath(fan, inp.retire_age, pl.need, w ? w.path : null),
      h("div", { class: "legend" }, h("span", {}, h("i", { class: "band" }), "most likely range"), h("span", {}, h("i", {}), "middle"), w ? h("span", {}, h("i", { class: "alt" }), "with your events") : null),
      h("div", { class: "explain" }, icon("info"), "We play out your plan 1,000 times with markets going up and down at random. The % is how many of those times the money lasts. 80%+ is usually considered solid."),
      !good && pl.monthly_needed ? h("div", { class: "note warn" }, icon("alert"), `Saving about ${$(pl.monthly_needed)}/mo would close the gap in the middle case.`) : "",
      h("div", { class: "row small muted" }, "CPP + OAS cover", bar(pl.pensions_cover_pct), `${pl.pensions_cover_pct}% of retirement spending`));
  };

  let t = 0, seq = 0;
  const run = () => {
    clearTimeout(t);
    ageLabel.textContent = `Retire at ${age.value}`;
    t = window.setTimeout(async () => {
      const mine = ++seq;
      const x = await call("retirement", { monthly: Number(saving.value), retire_age: Number(age.value), events });
      if (mine === seq) draw(x); // an older answer arriving late doesn't overwrite a newer one
    }, 150);
  };
  const drawChips = () => {
    chips.replaceChildren(
      ...events.map((e, k) => h("span", { class: "chip on" }, icon(EVENTS.find((x) => x[0] === e.kind)?.[2] ?? "star"), `${e.label} at ${e.at_age}`,
        h("button", { class: "btn icon ghost", "aria-label": "Remove", onclick: () => { events.splice(k, 1); drawChips(); run(); } }, icon("x")))),
      ...EVENTS.map(([kind, label, ic, one, mo, yrs]) => h("button", { class: "chip", onclick: () => addEvent(kind, label, one, mo, yrs) }, icon(ic), label)));
  };
  const addEvent = async (kind: string, label: string, one: number, mo: number, yrs: number) => {
    const at = h("input", { inputmode: "numeric", value: String(Math.min(i0.age + 3, 90)) }) as HTMLInputElement;
    const cost = h("input", { inputmode: "decimal", value: String(Math.abs(one)) }) as HTMLInputElement;
    const monthly = h("input", { inputmode: "decimal", value: String(-mo) }) as HTMLInputElement;
    const years = h("input", { inputmode: "numeric", value: String(yrs) }) as HTMLInputElement;
    await modal(label, h("div", { class: "grid g2" },
      field("At age", at),
      field(one < 0 ? "Money in" : "Costs (one time)", cost),
      field("Less saved each month", monthly),
      field("For how many years (0 = until you retire)", years)),
      [{ label: "Try it", primary: true, run: () => {
        events.push({ kind, label, at_age: Math.round(Number(at.value)) || i0.age, one_time: Math.round((Number(cost.value) || 0) * 100) * (one < 0 ? -1 : 1), monthly: -Math.round((Number(monthly.value) || 0) * 100), years: Math.round(Number(years.value)) || 0 });
        drawChips(); run();
      } }]);
  };
  draw(r);
  drawChips();
  saving.addEventListener("input", run);
  age.addEventListener("input", run);

  const saved = h("div", { class: "row" },
    ...(r.scenarios ?? []).map((sc: any) => h("button", { class: "chip", onclick: () => { events = JSON.parse(JSON.stringify(sc.events)); drawChips(); run(); } }, icon("list"), sc.name)),
    h("button", { class: "btn ghost", onclick: async () => {
      if (!events.length) return toast("Add an event first", true);
      const name = h("input", { placeholder: "e.g. House in 2029" }) as HTMLInputElement;
      await modal("Save this plan", field("Name", name), [{ label: "Save", primary: true, run: async () => {
        await exec("plan", { cmd: "save_scenario", id: crypto.randomUUID(), name: name.value || "My plan", events }); toast("Saved");
      } }]);
    } }, icon("check"), "Save these events"));

  return card("Retirement", "sunset", out,
    h("div", { class: "k", style: "margin-top:12px" }, "What if…"), chips, saved,
    h("div", { class: "grid g2", style: "margin-top:10px" },
      field(`Save each month (now ${$(i0.monthly_saving)}, from your last ${r.start.months_seen} months)`, saving),
      h("label", { class: "f" }, ageLabel, age)),
    h("div", { class: "small muted" }, "Sliders and events are a preview. To keep a change, set it in ", h("a", { href: "#", onclick: (e: Event) => { e.preventDefault(); go("inputs"); } }, "My numbers"), "."),
    r.missing.length ? h("div", { class: "note warn" }, icon("info"), "Add your CPP and OAS estimates in My numbers for a truer answer. Without them we assume none.") : null);
}

/** Read-only: the numbers this page uses. Edit them all in My numbers. */
function assumptionsCard(items: any[], _redo: () => void): HTMLElement {
  const stale = items.filter((i) => i.stale && i.hint && i.unit.startsWith("%")).length;
  const show = items.filter((i) => i.unit.startsWith("%") || i.key.endsWith("monthly"));
  return card("Numbers used", "sliders",
    h("div", { class: "grid g4" }, ...show.map((i) => h("div", {}, h("div", { class: "small muted" }, i.label), h("b", {}, i.value === null ? "not set" : `${i.value}${i.unit.startsWith("%") ? "%" : ""}`)))),
    stale ? h("div", { class: "note warn" }, icon("clock"), `${stale} to re-check`) : null,
    h("button", { class: "btn", style: "margin-top:10px", onclick: () => go("inputs") }, icon("edit"), "Edit in My numbers"));
}

function num(el: HTMLInputElement) {
  return toMinor(el.value) ?? 0;
}

function box(title: string, ic: string, inputs: [string, HTMLInputElement][], run: (out: HTMLElement) => Promise<void>) {
  const out = h("div", { style: "margin-top:10px" });
  // An empty box asks for its number; it never works one out from a blank.
  const go = () => inputs.some(([, i]) => !i.value.trim())
    ? out.replaceChildren(h("div", { class: "small muted" }, icon("edit"), " Fill in the empty box."))
    : run(out).catch((e) => out.replaceChildren(String(e)));
  inputs.forEach(([, i]) => i.addEventListener("change", go));
  go();
  return card(title, ic, h("div", { class: "grid g2" }, ...inputs.map(([l, i]) => field(l, i))), out);
}

const inp = (v: string, hint = "") => h("input", { value: v, inputmode: "decimal", placeholder: hint });

/** What the what-ifs start from: your own records, in whole dollars, or empty when there is nothing recorded
 *  (never a made-up figure). Change any of them to try something else. */
type Seed = { cash: string; spend: string; saving: string; saved: string };
async function seed(): Promise<Seed> {
  const [accts, r] = await Promise.all([call<any[]>("accounts").catch(() => []), call("retirement").catch(() => null)]);
  const whole = (minor: number | undefined) => (minor ? String(Math.round(minor / 100)) : "");
  const cash = accts.filter((a) => ["chequing", "savings", "cash"].includes(a.kind) && a.balance?.currency === CUR).reduce((n, a) => n + a.balance.minor, 0);
  const st = r?.start;
  return { cash: whole(Math.max(0, cash)), spend: whole(st?.monthly_spend?.minor), saving: whole(Math.max(0, st?.monthly_saving?.minor ?? 0)), saved: whole(st?.saved?.minor) };
}

function whatIfs(s: Seed): HTMLElement[] {
  return [runway(s), grow(s), afford(s), stress(s)];
}

function runway(sd: Seed) {
  const s = inp(sd.cash), e = inp(sd.spend), o = inp("0");
  return box("If income stopped", "clock", [["Savings", s], ["Monthly spending", e], ["Other income", o]], async (out) => {
    const r = await call("simulate", { kind: "runway", savings: num(s), expenses: num(e), other_income: num(o) });
    out.replaceChildren(h("div", { class: "stat" }, `${r.months} months`));
  });
}

function grow(sd: Seed) {
  const s = inp(sd.saved || "0"), m = inp(sd.saving), y = inp("20");
  return box("Saving every month", "trending-up", [["Start", s], ["Each month", m], ["Years", y]], async (out) => {
    const r = await call("simulate", { kind: "grow", start: num(s), monthly: num(m), years: Number(y.value) || 1 });
    out.replaceChildren(h("div", { class: "row" }, h("span", { class: "small muted" }, "Low"), h("b", {}, $(r.low)), h("span", { class: "small muted" }, "Mid"), h("b", {}, $(r.mid)), h("span", { class: "small muted" }, "High"), h("b", {}, $(r.high))),
      h("div", { class: "small muted" }, "In today's dollars"));
  });
}

function afford(sd: Seed) {
  const p = inp("", "What it costs"), c = inp(sd.cash), e = inp(sd.spend), su = inp(sd.saving);
  return box("Can I afford it?", "cart", [["Price", p], ["Cash now", c], ["Monthly spending", e], ["Monthly surplus", su]], async (out) => {
    const r = await call("simulate", { kind: "afford", price: num(p), cash: num(c), buffer_months: 3, expenses: num(e), surplus: num(su) });
    out.replaceChildren(r.months === 0 ? h("div", { class: "stat in" }, h("span", {}, icon("check")), " Yes, keeping 3 months' buffer")
      : r.months === null ? h("div", { class: "stat out" }, "Not without a surplus") : h("div", { class: "stat" }, `In ${r.months} months`));
  });
}

function stress(sd: Seed) {
  const v = inp(sd.saved), d = inp("30");
  return box("If the market drops", "alert", [["Portfolio", v], ["Drop %", d]], async (out) => {
    const r = await call("simulate", { kind: "stress", value: num(v), drop: (Number(d.value) || 0) / 100 });
    out.replaceChildren(h("div", { class: "stat out" }, $(r.after)), h("div", { class: "small muted" }, `About ${Math.round(r.months_to_recover / 12 * 10) / 10} years to recover at the mid return`));
  });
}
