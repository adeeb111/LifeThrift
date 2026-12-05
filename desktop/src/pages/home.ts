// Money sent home: how much went to family each year, through which service,
// and what each transfer really cost once you see what arrived.
import { call, exec } from "../api";
import { monthBars, steps } from "../charts";
import { card, empty, field, h, icon, modal, money, shortDate, toast, toMinor, EXP_OF } from "../ui";
import { go } from "../main";

let year = new Date().getFullYear();
const MON = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

export default async function home(root: HTMLElement) {
  const d = await call("remittance", { year });
  const redo = () => { root.replaceChildren(); home(root); };
  const $ = (m: any) => money(m, { whole: true });
  const yearSel = h("select", { "aria-label": "Year" }, ...(d.years.some(([y]: [number, number]) => y === year) ? d.years : [...d.years, [year, 0]]).sort((a: any, b: any) => b[0] - a[0]).map(([y]: [number, number]) => h("option", { value: String(y), selected: y === year }, String(y)))) as HTMLSelectElement;
  yearSel.addEventListener("change", () => { year = Number(yearSel.value); redo(); });
  root.append(h("header", { class: "page" }, h("h1", {}, "Money sent home"), h("div", { class: "spacer" }), yearSel));
  if (!d.count) {
    root.append(card("Nothing yet", "heart", empty("Transfers in the Sending money home category show up here. Remittance services like Taptap Send, Remitly and Wise are put there automatically.")));
    return;
  }
  const best = d.by_service.filter((s: any) => s.avg_rate).sort((a: any, b: any) => b.avg_rate - a.avg_rate)[0];
  const rates = d.by_service.map((s: any) => s.avg_rate).filter((x: any) => x);
  const maxRate = Math.max(...rates, 1);
  // Start the bars just below the worst rate so small differences show.
  const floor = rates.length > 1 ? Math.min(...rates) * 0.97 : 0;

  root.append(h("div", { class: "grid g2" },
    card(`${year}`, "heart",
      h("div", { class: "plan-head" },
        h("div", {}, h("div", { class: "k" }, "Sent"), h("div", { class: "big-num" }, $(d.total)), h("div", { class: "small muted" }, `${d.count} transfers`)),
        d.cost_known ? h("div", {}, h("div", { class: "k" }, "Cost you (fees + rate)"), h("div", { class: "big-num bad" }, $(d.cost_known))) : null,
        d.years.length > 1 ? h("div", {}, h("div", { class: "k" }, "All years"), h("b", {}, $({ minor: d.years.reduce((a: number, y: any) => a + y[1], 0), currency: d.currency.code ?? d.currency }))) : null),
      monthBars(d.by_month.map(([m, v]: [number, number]) => ({ label: MON[m - 1][0], value: v })), 640, 140),
      h("div", { class: "explain" }, icon("info"), "Sent = what left your account, fees included.")),
    card("Which service gives more", "scale",
      ...d.by_service.map((s: any) => h("div", { class: "row" },
        h("b", { style: "width:130px" }, s.name),
        h("div", { class: "grow" },
          s.avg_rate ? h("div", { class: "bar" }, h("i", { style: `width:${Math.max(4, ((s.avg_rate - floor) / (maxRate - floor || 1)) * 100)}%` })) : h("span", { class: "small muted" }, "add what arrived to compare"),
          h("div", { class: "small muted" }, `${s.count}× · ${$(s.sent)}${s.cost_bp !== null && s.cost_bp !== undefined ? ` · cost ${(s.cost_bp / 100).toFixed(1)}%` : ""}`)),
        s.avg_rate ? h("b", {}, s.avg_rate.toFixed(2)) : null)),
      best ? h("div", { class: "note" }, icon("check"), `${best.name} gave the most per dollar: ${best.avg_rate.toFixed(2)}.`) : null,
      h("div", { class: "explain" }, icon("info"), "Taka (or rupees) per dollar you sent, all-in. Higher is better."))));

  // One transfer, explained step by step.
  const sample = d.transfers.find((t: any) => t.received && t.ref_rate);
  if (sample) {
    const fair = Math.round((sample.received.minor / Math.pow(10, 2)) / sample.ref_rate * 100);
    root.append(card("Where one transfer's money went", "info",
      h("div", { class: "small muted" }, `${shortDate(sample.on)} · ${sample.service}`),
      steps([
        { label: "You sent", value: sample.sent.minor, kind: "base" },
        { label: "− Fee", value: sample.fee?.minor ?? 0, kind: "minus" },
        { label: "− Rate margin", value: Math.max(0, sample.cost.minor - (sample.fee?.minor ?? 0)), kind: "minus" },
        { label: "Worth on arrival", value: fair, kind: "good" },
      ]),
      h("div", { class: "explain" }, icon("info"), `They arrived as ${money(sample.received)}. At the mid-market rate you typed (${sample.ref_rate.toFixed(2)}) that's worth ${money({ minor: fair, currency: sample.sent.currency })}. The difference is what the service kept.`)));
  } else {
    root.append(h("div", { class: "note" }, icon("info"), "Add what arrived on a few transfers, and your mid-market rate in ", h("a", { href: "#", onclick: (e: Event) => { e.preventDefault(); go("inputs"); } }, "My numbers"), ", to see what each one really cost."));
  }

  root.append(card(`Transfers ${d.missing_detail ? `· ${d.missing_detail} need what arrived` : ""}`, "list",
    h("table", {}, h("thead", {}, h("tr", {}, h("th", {}, "Date"), h("th", {}, "Service"), h("th", { class: "r" }, "Sent"), h("th", { class: "r" }, "Arrived"), h("th", { class: "r" }, "Rate"), h("th", {}))),
      h("tbody", {}, ...d.transfers.map((t: any) => h("tr", {},
        h("td", {}, shortDate(t.on)), h("td", {}, t.service, t.recipient ? h("span", { class: "small muted" }, ` · ${t.recipient}`) : null),
        h("td", { class: "r" }, money(t.sent)), h("td", { class: "r" }, t.received ? money(t.received) : "—"), h("td", { class: "r" }, t.rate ? t.rate.toFixed(2) : ""),
        h("td", {}, h("button", { class: "btn ghost", onclick: () => detail(t, redo) }, icon(t.received ? "edit" : "plus"), t.received ? "" : "What arrived"))))))));
}

async function detail(t: any, redo: () => void) {
  const got = h("input", { inputmode: "decimal", value: t.received ? String(t.received.minor / 10 ** EXP_OF(t.received.currency)) : "", placeholder: "e.g. 10500" }) as HTMLInputElement;
  const cur = h("select", {}, ...["BDT", "INR", "PKR", "NPR", "LKR", "PHP", "USD", "EUR", "GBP"].map((c) => h("option", { value: c, selected: c === (t.received?.currency ?? "BDT") }, c))) as HTMLSelectElement;
  const fee = h("input", { inputmode: "decimal", value: t.fee ? String(t.fee.minor / 10 ** EXP_OF(t.fee.currency)) : "", placeholder: "0" }) as HTMLInputElement;
  const who = h("input", { value: t.recipient ?? "", placeholder: "Optional" }) as HTMLInputElement;
  const day = h("input", { inputmode: "decimal", value: t.day_rate ?? "", placeholder: "e.g. 88.10" }) as HTMLInputElement;
  const separate = h("input", { type: "checkbox", checked: !!t.fee_separate }) as HTMLInputElement;
  await modal(`${t.service} · ${money(t.sent)}`, h("div", { class: "grid g2" }, field("Arrived", got), field("Currency", cur), field("Fee you paid", fee), field("To", who),
    field(`Mid-market rate on ${shortDate(t.on)}`, day),
    h("label", { style: "display:flex;gap:6px;align-items:center" }, separate, "Fee was a separate bank line"),
    h("div", { class: "small muted", style: "grid-column:1/-1" }, icon("info"), " Rate from xe.com or Google for that day. Without it the true cost stays unknown (the Bank of Canada doesn't publish taka).")),
    [{ label: "Save", primary: true, run: async () => {
      const r = toMinor(got.value, cur.value);
      if (!r) { toast("Enter what arrived", true); return false; }
      try {
        await exec("money", { cmd: "set_remit_detail", txn_id: t.txn_id, received: { minor: r, currency: cur.value }, fee: fee.value.trim() ? { minor: toMinor(fee.value, t.sent.currency) ?? 0, currency: t.sent.currency } : null, recipient: who.value.trim() || null, ref_rate: day.value.trim() || null, fee_separate: separate.checked });
        redo();
      } catch (e) { toast(String(e), true); return false; }
    } }]);
}
