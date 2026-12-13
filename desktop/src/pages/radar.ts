import { call, exec } from "../api";
import { busy, card, empty, field, h, icon, modal, shortDate, tabs, toast, EXP_OF } from "../ui";
import { refreshNav } from "../main";

let tab = "alerts";

const KINDS: Record<string, string> = {
  bill_increase: "A bill goes up",
  category_spend: "Spending in a category jumps",
  due_soon: "Something is due soon",
  cash_floor: "Cash may run low",
  price_cross: "A stock reaches a price",
  day_move: "A watched stock moves a lot",
  near52_week: "A watched stock nears its 52-week high/low",
  event_soon: "Earnings or a dividend is coming",
  stale_quotes: "Prices are out of date",
};

export default async function radar(root: HTMLElement) {
  const redo = () => { root.replaceChildren(); radar(root); };
  root.append(h("header", { class: "page" }, h("h1", {}, "Alerts"), h("div", { class: "spacer" }), h("button", { class: "btn primary", onclick: () => addRule(redo) }, icon("plus"), "Rule")));
  root.append(tabs([["alerts", "Alerts", "bell"], ["rules", "Rules", "settings"]], tab, (k) => { tab = k; redo(); }));
  const body = h("div", {}, busy());
  root.append(body);
  if (tab === "alerts") {
    const all: any[] = await call("alerts", { unseen: false });
    const unseen = all.filter((a) => !a.seen).map((a) => a.id);
    body.replaceChildren(all.length
      ? card("Latest", "bell", ...all.map((a) => h("div", { class: "row", style: a.seen ? "opacity:.6" : "" }, h("span", { class: "tag" }, shortDate(a.created_at)), h("span", { class: "grow" }, a.title), a.detail ? h("span", { class: "small muted" }, a.detail) : null, h("span", { class: "small muted" }, a.rule))))
      : empty("Nothing yet. Radar checks when you open the app and when prices update."));
    if (unseen.length) { await call("alerts_seen", { ids: unseen }); refreshNav(); }
  } else {
    const rules: any[] = await call("rules");
    body.replaceChildren(rules.length
      ? card("Rules", "settings", ...rules.map((r) => {
          const sw = h("input", { type: "checkbox", checked: r.enabled, "aria-label": "On" });
          sw.addEventListener("change", async () => { await exec("radar", { cmd: "set_rule_enabled", id: r.id, enabled: sw.checked }); });
          return h("div", { class: "row" }, sw, h("span", { class: "grow" }, r.name), h("span", { class: "small muted" }, KINDS[r.spec?.source] ?? ""),
            h("button", { class: "btn icon ghost", "aria-label": "Delete", onclick: async () => { await exec("radar", { cmd: "delete_rule", id: r.id }); redo(); } }, icon("trash")));
        }))
      : empty("No rules"));
  }
}

async function addRule(done: () => void) {
  const kind = h("select", {}, ...["bill_increase", "due_soon", "cash_floor", "day_move", "near52_week", "event_soon"].map((k) => h("option", { value: k }, KINDS[k])));
  const num = h("input", { value: "5", inputmode: "numeric" });
  const name = h("input", { placeholder: "Name" });
  const hint = h("div", { class: "small muted" });
  const label: Record<string, string> = { bill_increase: "Percent", due_soon: "Days ahead", cash_floor: "Floor in dollars", day_move: "Percent", near52_week: "Within percent", event_soon: "Days ahead" };
  const upd = () => (hint.textContent = label[kind.value]);
  kind.addEventListener("change", upd);
  upd();
  await modal("New rule", h("div", { class: "grid", style: "gap:10px" }, field("When", kind), field("Value", num), hint, field("Name", name)), [{ label: "Save", primary: true, run: async () => {
    const n = Number(num.value);
    if (!Number.isFinite(n) || n < 0) { toast("Enter a number", true); return false; }
    const spec: any = { source: kind.value, cooldown_days: 1 };
    if (["bill_increase", "day_move", "near52_week"].includes(kind.value)) spec.pct = Math.round(n);
    if (["due_soon", "event_soon"].includes(kind.value)) spec.days = Math.round(n);
    if (kind.value === "cash_floor") {
      const cur = (await call("settings_get")).currency ?? "CAD";
      Object.assign(spec, { floor_minor: Math.round(n * 10 ** EXP_OF(cur)), currency: cur, days: 30 });
    }
    await exec("radar", { cmd: "save_rule", id: crypto.randomUUID(), name: name.value.trim() || KINDS[kind.value], spec_json: JSON.stringify(spec) });
    done();
  } }]);
}
