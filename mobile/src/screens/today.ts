import { h, icon, money, bar, signed } from "../ui";
import type { Snapshot } from "../snapshot";
import { push, app_ } from "../main";
import why from "./why";

const STATUS: Record<string, [string, string]> = { on_track: ["On track", "check"], tight: ["Tight", "alert-triangle"], over: ["Over", "alert-triangle"] };

// Today: one number first (safe to spend today), then three small gauges, then what needs you.
export default function today(s: Snapshot): HTMLElement {
  const t = s.today;
  const [label, ic] = STATUS[t.status];
  const monthPct = (t.day / t.days_in_month) * 100;
  const spentPct = t.plan.minor ? (t.spent.minor / t.plan.minor) * 100 : 0;
  const change = s.why.this_total.minor - s.why.base_total.minor;
  const compare = s.why.this_total.minor > 0 && s.why.base_total.minor > 0;
  const made = new Date(s.made_at);
  const age = (Date.now() - made.getTime()) / 3_600_000;
  const fresh = h("button", { class: `fresh ${age > 48 ? "warn" : ""}`, onclick: app_.refresh },
    icon("refresh-cw", 14), ` From your PC · ${made.toLocaleString("en-CA", { month: "short", day: "numeric", hour: "2-digit", minute: "2-digit" })}`);
  // Day one: nothing imported yet. Say what to do, not "Tight, $0 a day".
  if (t.empty) return h("div", {}, fresh, h("div", { class: "empty" }, icon("monitor", 40), h("p", {}, "Add this month's bank statement on your PC"), h("p", { class: "small" }, "Then open the newer summary here")));
  return h("div", {},
    h("button", { class: `fresh ${age > 48 ? "warn" : ""}`, onclick: app_.refresh },
      icon("refresh-cw", 14), ` From your PC · ${made.toLocaleString("en-CA", { month: "short", day: "numeric", hour: "2-digit", minute: "2-digit" })}`),
    h("section", { class: "hero" },
      h("div", { class: `pill ${t.status}` }, icon(ic, 14), label),
      h("div", { class: "k" }, "Safe to spend today"),
      h("div", { class: "huge" }, money(t.safe_per_day, true)),
      h("div", { class: "sub" }, `${signed(t.left_at_end)} left at month end`),
      h("div", { class: "pace" },
        h("div", { class: "pace-row" }, h("span", {}, "Spent"), bar(spentPct, spentPct > monthPct ? "warn" : "")),
        h("div", { class: "pace-row muted" }, h("span", {}, `Day ${t.day}`), bar(monthPct, "ghost")))),
    h("div", { class: "tiles" },
      tile("calendar", "Bills left", money(t.bills_left, true)),
      tile("shield", "Buffer", `${t.buffer_days} d`, t.buffer_days < 30),
      tile("piggy-bank", "Saving", `${t.saving_pct}%`)),
    t.low_data ? h("p", { class: "hint" }, icon("info", 14), " Rough until your PC has 2 months of statements") : null,
    !compare ? null : h("button", { class: "list-row card", onclick: () => push(why(s), s.why.this_label + " vs " + s.why.base_label) },
      icon("circle-help"), h("span", { class: "grow" }, change >= 0 ? `Why ${signed({ ...s.why.this_total, minor: change })} more in ${s.why.this_label}?` : `How you saved in ${s.why.this_label}`), icon("chevron-right", 18)),
    h("h2", {}, "Needs you"),
    s.needs.length ? null : h("p", { class: "hint" }, icon("check", 14), " Nothing needs you"),
    h("div", { class: "group" }, ...s.needs.slice(0, 3).map((n) => h("div", { class: "list-row" },
      h("span", { class: n.warn ? "warn" : "muted" }, icon(n.icon)), h("span", { class: "grow" }, n.text), n.detail ? h("span", { class: `small ${n.warn ? "warn" : "muted"}` }, n.detail) : null))),
  );
}

function tile(ic: string, k: string, v: string, warn = false): HTMLElement {
  return h("div", { class: "tile" }, h("span", { class: "muted" }, icon(ic, 18)), h("div", { class: `v ${warn ? "warn" : ""}` }, v), h("div", { class: "k" }, k));
}
