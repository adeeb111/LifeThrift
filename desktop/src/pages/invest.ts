// Investments: holdings and stock watchers. Watching only; nothing here can trade.
import { call, exec } from "../api";
import { amt, busy, card, empty, field, h, icon, modal, money, pct, range, shortDate, spark, tabs, toast, toMinor } from "../ui";

let tab = "watch";

export default async function invest(root: HTMLElement) {
  const redo = () => { root.replaceChildren(); invest(root); };
  const market = await call("market_status");
  const dot = (open: boolean, name: string) => h("span", { class: `tag${open ? " ok" : ""}` }, `${name} ${open ? "open" : "closed"}`);
  root.append(h("header", { class: "page" }, h("h1", {}, "Investments"), dot(market.toronto, "TSX"), dot(market.new_york, "NYSE"), h("div", { class: "spacer" }),
    h("button", { class: "btn", onclick: async () => { try { const r = await call("quotes_refresh"); toast(`${r.updated} prices updated${r.problems.length ? ` · ${r.problems.length} problem(s)` : ""}`); redo(); } catch (e) { toast(String(e), true); } } }, icon("refresh"), "Prices"),
    h("button", { class: "btn primary", onclick: () => addWatch(redo) }, icon("star"), "Watch")));
  root.append(tabs([["watch", "Watching", "star"], ["hold", "Holdings", "chart"], ["acb", "Cost base", "file"], ["div", "Dividends", "calendar"], ["mix", "Rebalance", "scale"]], tab, (k) => { tab = k; redo(); }));
  const body = h("div", {}, busy());
  root.append(body);
  await ({ watch: () => watch(body, redo), hold: () => holdings(body), acb: () => acb(body), div: () => dividends(body), mix: () => rebalance(body) } as Record<string, () => Promise<void>>)[tab]();
}

async function addWatch(done: () => void) {
  const sym = h("input", { placeholder: "AAPL, VFV.TO, BTCUSD", style: "text-transform:uppercase" });
  const note = h("input", { placeholder: "Why you're watching (optional)" });
  await modal("Watch a stock", h("div", { class: "grid", style: "gap:10px" }, field("Symbol", sym), field("Note", note), h("div", { class: "small muted" }, "Toronto symbols end in .TO")),
    [{ label: "Watch", primary: true, run: async () => {
      const out = await call("watch_add", { symbol: sym.value, note: note.value || null });
      toast(out.message ?? "Added");
      done();
    } }]);
}

async function watch(body: HTMLElement, redo: () => void) {
  const [rows, s] = await Promise.all([call<any[]>("watchlist"), call("settings_get")]);
  const noKey = !s.quote_keys.some((k: any) => k.set);
  const alert = async (w: any) => {
    const above = h("input", { placeholder: "e.g. 150.00", inputmode: "decimal" });
    const below = h("input", { placeholder: "e.g. 120.00", inputmode: "decimal" });
    const cur = w.price?.currency ?? "USD";
    await modal(`Alert for ${w.symbol}`, h("div", { class: "grid g2" }, field("At or above", above), field("At or below", below)),
      [{ label: "Save", primary: true, run: async () => {
        const a = above.value ? toMinor(above.value, cur) : null, b = below.value ? toMinor(below.value, cur) : null;
        if (a === null && b === null) { toast("Enter a level", true); return false; }
        await exec("radar", { cmd: "save_rule", id: crypto.randomUUID(), name: `${w.symbol} level`, spec_json: JSON.stringify({ source: "price_cross", security_id: w.security_id, above: a, below: b, cooldown_days: 1 }) });
        toast("Radar will tell you");
      } }]);
  };
  body.replaceChildren(
    noKey ? h("div", { class: "note warn", style: "margin-bottom:12px" }, icon("key"), "Add a free price-service key in Vault › Settings to get prices") : h("span"),
    rows.length
      ? h("table", {}, h("thead", {}, h("tr", {}, h("th", {}, "Symbol"), h("th", {}, ""), h("th", { class: "r" }, "Price"), h("th", { class: "r" }, "Today"), h("th", {}, "52-week"), h("th", {}, "Next"), h("th", {}, ""))),
          h("tbody", {}, ...rows.map((w) => h("tr", {},
            h("td", {}, h("b", {}, w.symbol), w.held ? h("span", { class: "tag ok", style: "margin-left:6px" }, "own") : null, h("div", { class: "small muted" }, w.note ?? w.name ?? "")),
            h("td", {}, spark(w.spark)),
            h("td", { class: "r" }, h("span", { class: "amt" }, money(w.price)), w.stale ? h("div", { class: "small muted", title: w.quoted_at ?? "" }, "old") : h("div", { class: "small muted" }, w.quoted_at ? new Date(w.quoted_at).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" }) : "")),
            h("td", { class: "r" }, pct(w.change_bp)),
            h("td", { style: "min-width:110px" }, range(w.range_pct)),
            h("td", {}, w.next_event ? h("span", { class: "tag" }, `${w.next_event[0]} ${shortDate(w.next_event[1])}`) : null),
            h("td", { class: "r" },
              h("button", { class: "btn icon ghost", title: "Alert me", "aria-label": "Alert", onclick: () => alert(w) }, icon("bell")),
              h("button", { class: "btn icon ghost", title: "Stop watching", "aria-label": "Remove", onclick: async () => { await exec("invest", { cmd: "remove_watch", id: w.id }); redo(); } }, icon("trash")))))))
      : empty("Watch a stock to see it here"),
    h("div", { class: "small muted", style: "margin-top:10px" }, "Prices refresh while markets are open, inside your free plan. Delayed prices are normal."));
}

async function holdings(body: HTMLElement) {
  const [rows, ex] = await Promise.all([call<any[]>("holdings"), call("exposure")]);
  const total = ex.by_symbol.reduce((a: number, x: any) => a + x[1], 0) || 1;
  body.replaceChildren(rows.length
    ? h("div", { class: "grid", style: "gap:14px" },
        h("table", {}, h("thead", {}, h("tr", {}, h("th", {}, "Symbol"), h("th", { class: "r" }, "Qty"), h("th", { class: "r" }, "Book"), h("th", { class: "r" }, "Value"), h("th", { class: "r" }, "Gain"), h("th", {}, ""))),
          h("tbody", {}, ...rows.map((x) => h("tr", {}, h("td", {}, h("b", {}, x.symbol)), h("td", { class: "r" }, x.quantity), h("td", { class: "r" }, money(x.book_cost)),
            h("td", { class: "r" }, money(x.market_value)), h("td", { class: "r" }, x.gain ? amt(x.gain) : "—"), h("td", {}, x.stale ? h("span", { class: "tag warn" }, "old price") : null))))),
        card("Biggest positions", "chart", ...ex.by_symbol.slice(0, 8).map((x: any) => h("div", { class: "row" }, h("span", { style: "width:90px" }, x[0]), h("div", { class: "grow" }, h("div", { class: "bar" }, h("i", { style: `width:${(x[1] / total) * 100}%` }))), h("span", { class: "small muted" }, `${Math.round((x[1] / total) * 100)}%`)))),
        ex.top_concentration_pct > 40 ? h("div", { class: "note warn" }, icon("alert"), `One holding is ${ex.top_concentration_pct}% of the portfolio`) : h("span"))
    : empty("Import a broker file in Capture to see holdings"));
}

async function acb(body: HTMLElement) {
  const rows: any[] = await call("acb");
  body.replaceChildren(rows.length
    ? h("div", {}, h("table", {}, h("thead", {}, h("tr", {}, h("th", {}, "Symbol"), h("th", { class: "r" }, "Qty"), h("th", { class: "r" }, "ACB (CAD)"), h("th", { class: "r" }, "Realized"), h("th", {}, ""))),
        h("tbody", {}, ...rows.map((x) => h("tr", {}, h("td", {}, x.symbol), h("td", { class: "r" }, x.quantity), h("td", { class: "r" }, money(x.acb_cad)), h("td", { class: "r" }, amt(x.realized_gain_cad)),
          h("td", {}, x.incomplete ? h("span", { class: "tag warn", title: x.notes.join("; ") }, "incomplete") : null))))),
        h("div", { class: "small muted", style: "margin-top:8px" }, "Taxable accounts only. An estimate, not tax advice; superficial-loss rules aren't applied."))
    : empty("No taxable trades yet"));
}

async function dividends(body: HTMLElement) {
  const rows: [string, string, any][] = await call("dividends");
  body.replaceChildren(rows.length
    ? card("Last 12 months", "calendar", ...rows.map(([d, s, m]) => h("div", { class: "row" }, h("span", { class: "tag" }, shortDate(d)), h("span", { class: "grow" }, s), amt(m))))
    : empty("No dividends recorded"));
}


/** New money in: what to buy so the mix moves toward your targets, without selling. */
async function rebalance(body: HTMLElement) {
  const cash = h("input", { inputmode: "decimal", value: "1000" }) as HTMLInputElement;
  const out = h("div", {});
  const run = async () => {
    const r = await call("rebalance", { cash: cash.value || "0" });
    if (!r.buys.length) { out.replaceChildren(empty("Add holdings first")); return; }
    const max = Math.max(...r.buys.map((b: any) => Math.max(b.now_pct, b.target_pct, b.after_pct)), 1);
    const row = (b: any) => h("div", { class: "row" },
      h("b", { style: "width:90px" }, b.symbol),
      h("div", { class: "grow" },
        h("div", { class: "row small muted" }, h("span", { style: "width:40px" }, "now"), barAt(b.now_pct / max * 100), `${b.now_pct.toFixed(1)}%`),
        h("div", { class: "row small" }, h("span", { style: "width:40px" }, "after"), barAt(b.after_pct / max * 100), `${b.after_pct.toFixed(1)}% · target ${b.target_pct.toFixed(1)}%`)),
      h("span", { class: "big-num", style: "font-size:18px;width:120px;text-align:right" }, b.buy > 0 ? money({ minor: b.buy, currency: r.currency }) : "—"));
    out.replaceChildren(...r.buys.map(row),
      ...(r.missing_fx?.length ? [h("div", { class: "note warn" }, icon("alert"), `Left out: ${r.missing_fx.join(", ")}. Update exchange rates in Vault to include them.`)] : []),
      h("div", { class: "explain" }, icon("info"), r.has_targets ? "Fills the most underweight first. Nothing is sold, so no tax is triggered." : "No targets set, so this keeps today's mix. Set targets to steer it."),
      targetsEditor(r.buys, run));
  };
  cash.addEventListener("change", run);
  body.replaceChildren(card("Investing new money", "scale", field("Amount to invest", cash), out));
  await run();
}

function barAt(pct: number) {
  return h("div", { class: "bar", style: "flex:1" }, h("i", { style: `width:${Math.max(1, Math.min(100, pct))}%` }));
}

function targetsEditor(buys: any[], done: () => void): HTMLElement {
  const ins = buys.map((b: any) => [b.symbol, h("input", { inputmode: "decimal", value: b.target_pct.toFixed(2), style: "width:80px" }) as HTMLInputElement] as const);
  const sum = h("span", { class: "small muted" });
  const upd = () => { const t = ins.reduce((a, [, i]) => a + (Number(i.value) || 0), 0); sum.textContent = `Total ${t.toFixed(2)}%`; sum.className = Math.abs(t - 100) < 0.05 ? "small muted" : "small warn"; };
  ins.forEach(([, i]) => i.addEventListener("input", upd));
  upd();
  return h("details", { style: "margin-top:10px" }, h("summary", {}, "Set targets"),
    h("div", { class: "grid g4" }, ...ins.map(([s, i]) => field(`${s} %`, i))), sum,
    h("button", { class: "btn primary", onclick: async () => {
      const targets = ins.map(([s, i]) => [s, Math.round((Number(i.value) || 0) * 100)]);
      try { await exec("invest", { cmd: "set_targets", targets }); toast("Targets saved"); done(); } catch (e) { toast(String(e), true); }
    } }, icon("check"), "Save targets"));
}
