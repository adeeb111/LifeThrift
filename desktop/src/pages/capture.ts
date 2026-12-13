// Capture: receipts and bank/broker files in; review what was read; confirm matches.
import { call, exec, pickFile, saveFile } from "../api";
import { amt, busy, card, empty, field, h, icon, isoToday, modal, money, shortDate, tabs, toast, toMinor, EXP_OF, type Money } from "../ui";
import { go } from "../main";
import { coverageCard } from "../review";

let tab = "inbox";

export default async function capture(root: HTMLElement) {
  root.append(h("header", { class: "page" }, h("h1", {}, "Add files"), h("div", { class: "spacer" }),
    h("button", { class: "btn", onclick: () => importBank(root) }, icon("bank"), "Bank file"),
    h("button", { class: "btn", onclick: () => importBroker(root) }, icon("trending-up"), "Broker file"),
    h("button", { class: "btn", title: "Amazon → Request your data → Your Orders", onclick: () => importAmazon() }, icon("cart"), "Amazon orders"),
    h("button", { class: "btn", title: "Saved emails (.eml, Outlook .msg) or a mailbox export (.mbox). Or copy an email and press Ctrl+V.", onclick: () => importEmails() }, icon("mail"), "Emails"),
    h("button", { class: "btn primary", onclick: () => importReceipt(root) }, icon("receipt"), "Receipt")));
  root.append(tabs([["inbox", "To review", "list"], ["receipts", "Receipts", "receipt"]], tab, (k) => { tab = k; root.replaceChildren(); capture(root); }));
  const body = h("div", {}, busy());
  root.append(body);
  if (tab === "inbox") await inbox(body, root);
  else await receiptList(body);
}

async function inbox(body: HTMLElement, root: HTMLElement) {
  const matches: any[] = await call("matches");
  const receipts: any[] = (await call<any[]>("receipts")).filter((r) => r.review !== "accepted" && r.review !== "rejected");
  body.replaceChildren(await coverageCard(), h("div", { style: "height:14px" }));
  const label: Record<string, string> = { receipt: "Receipt paid by", transfer: "Transfer", txn: "Same charge twice?" };
  const side = (x: any) => x ? h("div", { class: "s" }, h("div", { class: "t" }, `${x.where} · ${shortDate(x.date)}`), h("div", { style: "display:flex;gap:8px" }, h("span", { class: "grow", style: "overflow:hidden;text-overflow:ellipsis;white-space:nowrap" }, x.what), amt(x.amount))) : h("div", { class: "s" }, "—");
  body.append(card("Matches", "link",
    ...(matches.length
      ? matches.map(({ m, left, right }) => h("div", { class: "row", style: "flex-wrap:wrap" },
          h("div", { style: "width:100%;display:flex;gap:8px;align-items:center" }, h("span", { class: "tag" }, label[m.left_kind] ?? m.left_kind), h("span", { class: "small muted" }, m.reason)),
          h("div", { class: "side-by-side" }, side(left), icon("link"), side(right)),
          h("button", { class: "btn", title: m.left_kind === "txn" ? "It was charged once; remove the extra" : "Yes, same money", onclick: () => resolve(m, true, root) }, icon("check"), m.left_kind === "txn" ? "Duplicate" : "Same"),
          h("button", { class: "btn ghost", title: "Both are real", onclick: () => resolve(m, false, root) }, icon("x"), m.left_kind === "txn" ? "Both real" : "Different")))
      : [empty("Nothing to match")])));
  body.append(h("div", { style: "height:14px" }), card("Receipts to check", "receipt",
    ...(receipts.length
      ? receipts.map((r) => h("div", { class: "row" }, h("span", { class: `tag${r.review === "mismatch" ? " warn" : ""}` }, r.review === "mismatch" ? "doesn't add up" : "check"),
          h("span", { class: "grow" }, r.merchant), h("span", { class: "small muted" }, shortDate(r.purchased_on)), amt({ ...r.total, minor: -r.total.minor }),
          r.review === "mismatch"
            ? h("button", { class: "btn", onclick: () => fixReceipt(r.id, root) }, icon("settings"), "Fix")
            : h("button", { class: "btn", "aria-label": "Accept", onclick: async () => { try { await exec("capture", { cmd: "accept_receipt", id: r.id }); go("capture"); } catch (e) { toast(String(e), true); } } }, icon("check"), "OK"),
          h("button", { class: "btn ghost", title: "Not a receipt, or a copy: leave it out", "aria-label": "Reject", onclick: async () => { try { await exec("capture", { cmd: "reject_receipt", id: r.id }); toast("Left out"); go("capture"); } catch (e) { toast(String(e), true); } } }, icon("x"))))
      : [empty("All receipts checked")])));
}

async function resolve(m: any, accept: boolean, root: HTMLElement) {
  try {
    await exec("capture", { cmd: "resolve_match", left_kind: m.left_kind, left_id: m.left_id, right_kind: m.right_kind, right_id: m.right_id, accept });
    root.replaceChildren();
    capture(root);
  } catch (e) { toast(String(e), true); }
}

async function receiptList(body: HTMLElement) {
  const rs: any[] = await call("receipts", { limit: 500 });
  body.replaceChildren(rs.length
    ? h("table", {}, h("thead", {}, h("tr", {}, h("th", {}, "Date"), h("th", {}, "Store"), h("th", {}, ""), h("th", { class: "r" }, "Total"))),
        h("tbody", {}, ...rs.map((r) => h("tr", {}, h("td", {}, shortDate(r.purchased_on)), h("td", {}, r.merchant),
          h("td", {}, r.matched ? h("span", { class: "tag ok" }, "matched") : null, " ", h("span", { class: "tag" }, r.review)),
          h("td", { class: "r" }, money(r.total))))))
    : empty("No receipts yet"));
}

/** Any file from drop, paste, the watched folder or a button lands here. */
export async function importFile(path: string, hint?: { kind?: string; guess?: string; why?: string }) {
  const root = document.querySelector("main") as HTMLElement;
  const c = hint?.kind ? hint : await call<{ kind: string; guess?: string; why?: string }>("classify_file", { path });
  const name = path.split(/[\\/]/).pop() ?? "file";
  switch (c.kind) {
    case "bank": return importBank(root, path);
    case "broker": return importBroker(root, path);
    case "amazon": return importAmazon(path);
    case "email": return importEmails(path);
    case "receipt": return importReceipt(root, path);
    case "backup": return toast("That's a LifeThrift backup. Restore it from Vault.", true);
    case "ask": {
      let pick = "";
      await modal(name, h("div", { class: "choose" },
        h("button", { class: `big-choice${c.guess === "bank" ? " on" : ""}`, onclick: (e: Event) => { pick = "bank"; (e.currentTarget as HTMLElement).closest(".modal")?.querySelector<HTMLButtonElement>(".btn.primary")?.click(); } }, icon("bank"), h("b", {}, "Bank or card"), h("span", { class: "small muted" }, "Statement or app screenshot")),
        h("button", { class: `big-choice${c.guess === "receipt" ? " on" : ""}`, onclick: (e: Event) => { pick = "receipt"; (e.currentTarget as HTMLElement).closest(".modal")?.querySelector<HTMLButtonElement>(".btn.primary")?.click(); } }, icon("receipt"), h("b", {}, "Receipt"), h("span", { class: "small muted" }, "Store or online order"))),
        [{ label: "Next", primary: true, run: () => { if (!pick) pick = c.guess || ""; return !!pick; } }]);
      if (pick === "bank") return importBank(root, path);
      if (pick === "receipt") return importReceipt(root, path);
      return;
    }
    default: return toast(c.why ?? "Can't import that file", true);
  }
}

async function importReceipt(root: HTMLElement, given?: string) {
  const path = given ?? await pickFile("Receipt", ["jpg", "jpeg", "png", "heic", "webp", "tif", "tiff", "pdf"]);
  if (!path) return;
  toast("Reading receipt…");
  let res: any;
  try { res = await call("receipt_import", { path }); } catch (e) { return toast(String(e), true); }
  if (res.existing_receipt) toast("You already have this receipt. Saving updates it, not adds another.");
  else if (res.duplicate) toast("Already have this file; reading it again");
  const d = res.draft;
  await editReceipt({ id: "", document_id: res.document_id, merchant: d.merchant ?? "", date: d.date ?? isoToday(), total: d.total, tax: d.tax, lines: d.lines ?? [], problems: d.problems ?? [] }, root);
}

async function fixReceipt(id: string, root: HTMLElement) {
  const r = await call("receipt_get", { id });
  await editReceipt({ id: r.receipt.id, document_id: r.receipt.document_id, merchant: r.receipt.merchant, date: r.receipt.date, total: r.receipt.total, tax: r.receipt.tax, lines: r.lines, problems: ["items don't add up to the total"] }, root);
}

type Draft = { id: string; document_id: string | null; merchant: string; date: string; total: Money | null; tax: Money | null; lines: any[]; problems: string[] };

async function editReceipt(d: Draft, root: HTMLElement) {
  const cur = d.total?.currency ?? "CAD";
  const merchant = h("input", { value: d.merchant });
  const date = h("input", { type: "date", value: d.date });
  const plain = (m: number) => { const e = EXP_OF(cur); return (m / 10 ** e).toFixed(e); };
  const total = h("input", { value: d.total ? plain(d.total.minor) : "", inputmode: "decimal" });
  const tax = h("input", { value: d.tax ? plain(d.tax.minor) : "", inputmode: "decimal" });
  const lines = d.lines.map((l: any) => ({ ...l }));
  const list = h("div", {});
  const sum = h("div", { class: "small" });
  const redraw = () => {
    const lineTotal = lines.reduce((a: number, l: any) => a + l.amount.minor - l.discount.minor, 0);
    const t = toMinor(total.value, cur) ?? 0, x = toMinor(tax.value, cur) ?? 0;
    const ok = lineTotal + x === t;
    sum.replaceChildren(h("span", { class: ok ? "tag ok" : "tag warn" }, ok ? "adds up" : `off by ${money({ minor: t - lineTotal - x, currency: cur })}`));
    list.replaceChildren(...lines.map((l: any, i: number) => {
      const a = h("input", { value: plain(l.amount.minor - l.discount.minor), style: "width:90px;text-align:right", onchange: (e: Event) => { const v = toMinor((e.target as HTMLInputElement).value, cur); if (v !== null) { l.amount = { minor: v, currency: cur }; l.discount = { minor: 0, currency: cur }; redraw(); } } });
      return h("div", { class: "row" }, h("input", { class: "grow", value: l.raw_text, oninput: (e: Event) => { l.raw_text = (e.target as HTMLInputElement).value; l.product = null; } }), a,
        h("button", { class: "btn icon ghost", "aria-label": "Remove line", onclick: () => { lines.splice(i, 1); redraw(); } }, icon("trash")));
    }));
  };
  [total, tax].forEach((x) => x.addEventListener("input", redraw));
  redraw();
  const problems = d.problems.length ? h("div", { class: "note warn" }, icon("alert"), d.problems.join(" · ")) : null;
  await modal("Check the receipt", h("div", { class: "grid", style: "gap:10px" }, problems,
    h("div", { class: "grid g4" }, field("Store", merchant), field("Date", date), field("Tax", tax), field("Total", total)), sum, list,
    h("button", { class: "btn ghost", onclick: () => { lines.push({ raw_text: "", quantity: "1", amount: { minor: 0, currency: cur }, discount: { minor: 0, currency: cur }, product: null, unit: null, unit_price: null, bbox: null }); redraw(); } }, icon("plus"), "Line")),
    [{ label: "Save", primary: true, run: async () => {
      const t = toMinor(total.value, cur);
      if (!merchant.value.trim() || t === null) { toast("Store and total are needed", true); return false; }
      const tx = toMinor(tax.value, cur);
      const receipt = { id: d.id, document_id: d.document_id, merchant: merchant.value.trim(), purchased_on: date.value, currency: cur,
        subtotal: null, tax: tx !== null ? { minor: tx, currency: cur } : null, total: { minor: t, currency: cur }, lines };
      const out = await call("receipt_save", { receipt, accept: true });
      toast(out.outcome.message ?? "Saved");
      go(out.outcome.message ? "capture" : "groceries");
    } }]);
}

async function chooseAccount(kinds?: string[]): Promise<any | null> {
  const accts: any[] = (await call<any[]>("accounts")).filter((a) => !kinds || kinds.includes(a.kind));
  const sel = h("select", {}, ...accts.map((a) => h("option", { value: a.id }, a.name)), h("option", { value: "__new" }, "+ New account"));
  let picked: any = null;
  await modal("Which account?", field("Account", sel), [{ label: "Next", primary: true, run: async () => {
    if (sel.value === "__new") picked = await newAccount(kinds?.[0]);
    else picked = accts.find((a) => a.id === sel.value);
  } }]);
  return picked;
}

export async function newAccount(kind = "chequing"): Promise<any | null> {
  const name = h("input", { placeholder: "e.g. TD Chequing" });
  const k = h("select", {}, ...["chequing", "savings", "credit_card", "line_of_credit", "loan", "mortgage", "investment", "tfsa", "rrsp", "fhsa", "cash"].map((x) => h("option", { value: x, selected: x === kind }, x.replace(/_/g, " "))));
  const cur = h("select", {}, ...["CAD", "USD", "BDT", "EUR", "GBP", "INR"].map((c) => h("option", { value: c }, c)));
  const opening = h("input", { value: "0", inputmode: "decimal" });
  const since = h("input", { type: "date", value: isoToday() });
  let created: any = null;
  await modal("New account", h("div", { class: "grid g2" }, field("Name", name), field("Type", k), field("Currency", cur), field("Balance on start date", opening), field("Start date", since),
    h("div", { class: "small muted", style: "grid-column:1/-1" }, icon("info"), " Balance at the start of that day. Older statements still import as history; they don't change it. Cards and loans: what you owe (type -50 if they owe you).")),
    [{ label: "Create", primary: true, run: async () => {
      const m = toMinor(opening.value, cur.value);
      if (!name.value.trim() || m === null) { toast("Name and balance are needed", true); return false; }
      const liability = ["credit_card", "line_of_credit", "loan", "mortgage"].includes(k.value);
      const id = crypto.randomUUID();
      // Owed on a card or loan is stored as negative; a card in credit (typed with a minus) as positive.
      const open: Money = { minor: liability ? -m : m, currency: cur.value };
      await exec("core", { cmd: "create_account", account: { id, name: name.value.trim(), institution: null, kind: k.value, currency: cur.value, opening: open, opening_date: since.value } });
      created = { id, name: name.value.trim(), kind: k.value };
    } }]);
  return created;
}

async function importBank(root: HTMLElement, given?: string) {
  const path = given ?? await pickFile("Statement, export or screenshot", ["csv", "ofx", "qfx", "txt", "pdf", "png", "jpg", "jpeg", "heic", "webp"]);
  if (!path) return;
  const acct = await chooseAccount();
  if (!acct) return;
  await previewBank(root, path, acct);
}

async function previewBank(root: HTMLElement, path: string, acct: { id: string }, mapping?: any) {
  let res: any;
  try { res = await call("import_preview", { path, account_id: acct.id, mapping: mapping ?? null }); } catch (e) { return toast(String(e), true); }
  const rows = res.preview.rows as any[];
  if (!rows.length) return offerSample(path);
  const skipped = res.preview.skipped as [number, string][];
  // Same day, amount and name more than once: worth a look (CSV previews don't list these themselves).
  const repeats: number[][] = res.preview.repeats ?? (() => {
    const g = new Map<string, number[]>();
    rows.forEach((r, i) => { const k = `${r.posted_on}|${r.amount.minor}|${r.counterparty ?? ""}`; g.set(k, [...(g.get(k) ?? []), i]); });
    return [...g.values()].filter((x) => x.length > 1);
  })();
  // CSV only: two things a file can't tell us for sure. Offer a one-click switch for each.
  const m = res.kind === "csv" ? res.preview.mapping : null;
  const dm = m && ["%m/%d/%Y", "%d/%m/%Y", "%m/%d/%y", "%d/%m/%y"].includes(m.date_format);
  const unsure = dm && rows.every((r) => Number(r.posted_on.slice(8, 10)) <= 12);
  const swap = (f: string) => f.startsWith("%m") ? f.replace("%m/%d", "%d/%m") : f.replace("%d/%m", "%m/%d");
  const switches = m ? h("div", { class: "row", style: "flex-wrap:wrap;gap:6px" },
    unsure ? h("span", { class: "small warn" }, icon("alert"), ` Read as ${m.date_format.startsWith("%m") ? "month/day" : "day/month"}. Every date fits both ways.`) : null,
    dm ? h("button", { class: "btn ghost small", onclick: () => { document.querySelector(".modal-back")?.remove(); previewBank(root, path, acct, { ...m, date_format: swap(m.date_format) }); } }, icon("calendar"), "Swap day and month") : null,
    m.amount && ("Signed" in m.amount || "SignedInverted" in m.amount) ? h("button", { class: "btn ghost small", onclick: () => {
      document.querySelector(".modal-back")?.remove();
      const col = (m.amount.Signed ?? m.amount.SignedInverted).col;
      previewBank(root, path, acct, { ...m, amount: "Signed" in m.amount ? { SignedInverted: { col } } : { Signed: { col } } });
    } }, icon("sync"), "In and out look reversed") : null) : null;
  const check = res.preview.adds_up === true
    ? h("div", { class: "note" }, icon("check"), `Adds up: opening ${money(res.preview.opening)} → closing ${money(res.preview.closing)}`)
    : res.preview.adds_up === false
      ? h("div", { class: "note warn" }, icon("alert"), "Doesn't add up to the closing balance. Some rows may be missing; check before importing.")
      : null;
  const rep = repeats.length
    ? h("div", { class: "note warn" }, icon("alert"), `${repeats.length} charge(s) appear more than once on the same day. They'll be imported and listed under To review so you can say if they're real.`)
    : null;
  const ins = rows.filter((r) => r.amount.minor > 0).reduce((a, r) => a + r.amount.minor, 0);
  const outs = rows.filter((r) => r.amount.minor < 0).reduce((a, r) => a + r.amount.minor, 0);
  const cur = rows[0]?.amount.currency ?? "CAD";
  await modal(`${rows.length} transactions found`, h("div", { class: "grid", style: "gap:10px" }, check, rep, switches,
    h("div", { class: "grid g3" }, card("In", "arrowDown", amt({ minor: ins, currency: cur })), card("Out", "arrowUp", amt({ minor: outs, currency: cur })), card("Skipped", "alert", h("b", {}, String(skipped.length)))),
    skipped.length ? h("div", { class: "small muted" }, skipped.slice(0, 5).map(([n, why]) => `row ${n}: ${why}`).join(" · ")) : null,
    h("table", {}, h("tbody", {}, ...rows.slice(0, 12).map((r, i) => h("tr", {}, h("td", {}, shortDate(r.posted_on)), h("td", {}, r.counterparty ?? "",
      repeats.some((g) => g.includes(i)) ? h("span", { class: "tag warn", style: "margin-left:6px" }, "repeat?") : null), h("td", { class: "r" }, amt(r.amount)))))),
    rows.length > 12 ? h("div", { class: "small muted" }, `…and ${rows.length - 12} more`) : null),
    [{ label: "Import", primary: true, run: async () => {
      const out = await call("import_commit", { account_id: acct.id, rows, source_kind: res.kind, path, preview: { period: res.preview.period, opening: res.preview.opening, closing: res.preview.closing, adds_up: res.preview.adds_up } });
      toast(`${out.outcome.inserted} added · ${out.outcome.skipped_duplicates} already here · ${out.suggestions} to match`);
      go("spending");
    } }]);
}

async function importBroker(root: HTMLElement, given?: string) {
  const path = given ?? await pickFile("Broker activity", ["csv"]);
  if (!path) return;
  const acct = await chooseAccount(["investment", "tfsa", "rrsp", "fhsa"]);
  if (!acct) return;
  try {
    const out = await call("broker_import", { path, account_id: acct.id });
    toast(`${out.trades} trades added${out.skipped?.length ? ` · ${out.skipped.length} rows skipped` : ""}`);
    go("invest");
  } catch (e) { toast(String(e), true); }
}


/** We couldn't read this bank's layout: let the person save a scrambled copy
 *  (names and numbers hidden) that they can choose to share so it gets supported. */
async function offerSample(path: string) {
  let pick = false;
  await modal("Can't read this one yet", h("div", { class: "grid", style: "gap:10px" },
    h("div", {}, "LifeThrift doesn't know this bank's layout yet."),
    h("div", { class: "explain" }, icon("shield"), "You can save a scrambled copy: names become xxxx and every digit is swapped, so only the layout is left. Read it before sharing it with anyone.")),
    [{ label: "Save scrambled copy", primary: true, run: () => { pick = true; } }]);
  if (!pick) return;
  try {
    const text: string = await call("sample", { path });
    const dest = await saveFile("statement-layout.txt", "Text", ["txt"]);
    if (!dest) return;
    await call("write_text", { path: dest, text });
    toast("Saved. Nothing was sent anywhere.");
  } catch (e) { toast(String(e), true); }
}


/** Amazon order history → one receipt per order, with items, matched to the card charge. */
export async function importAmazon(given?: string) {
  const path = given ?? await pickFile("Amazon order history (Retail.OrderHistory CSV)", ["csv"]);
  if (!path) return;
  try {
    const r = await call("amazon_import", { path });
    toast(`${r.added} Amazon orders added${r.already ? `, ${r.already} already in` : ""}. They'll match your card charges.`);
    go("capture");
  } catch (e) { toast(String(e), true); }
}

/** Saved emails or a mailbox export → named e-Transfers, linked card payments, trades, tax filing, receipts. */
export async function importEmails(given?: string) {
  const path = given ?? await pickFile("Emails (.eml, .msg) or a mailbox export (.mbox)", ["eml", "msg", "mbox"]);
  if (!path) return;
  try {
    emailSummary(await call("email_import", { path, save: true }));
    go("capture");
  } catch (e) { toast(String(e), true); }
}

/** One short line for what an email import did. */
export function emailSummary(r: any, quiet = false) {
  const c = r.counts ?? {};
  const parts = [
    c.receipts && `${c.receipts} receipt${c.receipts > 1 ? "s" : ""}`, c.named && `${c.named} e-Transfer${c.named > 1 ? "s" : ""} named`,
    c.linked && `${c.linked} card payment${c.linked > 1 ? "s" : ""}`, c.trades && `${c.trades} trade${c.trades > 1 ? "s" : ""}`,
    c.dividends && `${c.dividends} dividend${c.dividends > 1 ? "s" : ""}`, c.tax_years && "tax filing noted",
  ].filter(Boolean);
  if (parts.length) toast(`${r.emails > 1 ? `From ${r.emails} emails: ` : "Email: "}${parts.join(" · ")}`);
  else if (!quiet) toast(c.unmatched ? "Saved, but no matching bank line yet. Add the statement first." : "Nothing to add from that email");
  for (const n of r.needs ?? []) toast(n, true);
}
