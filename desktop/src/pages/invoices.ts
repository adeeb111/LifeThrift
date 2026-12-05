// Invoices (IDEA-002): your own work and customers' businesses kept in separate books.
// Drafts change; final papers don't (corrections are credit notes). Numbers have no gaps.
import { call, exec, saveFile } from "../api";
import { busy, card, empty, field, h, icon, isoToday, modal, money, shortDate, tabs, toast, toMinor, EXP_OF } from "../ui";

let book = "";
let tab = "papers";

const STATE: Record<string, [string, string]> = {
  draft: ["Draft", ""], template: ["Repeats", ""], open: ["Sent", ""], part_paid: ["Part paid", "warn"],
  paid: ["Paid", "ok"], overdue: ["Overdue", "warn"], credited: ["Credited", ""], quote: ["Quote", ""], credit: ["Credit", ""],
  refund_due: ["Refund due", "warn"],
};

export default async function invoices(root: HTMLElement) {
  const redo = () => { root.replaceChildren(); invoices(root); };
  const d = await call("inv_books");
  if (!d.books.find((b: any) => b.id === book)) book = d.books[0]?.id ?? "";
  const b = d.books.find((x: any) => x.id === book);
  const pick = h("select", { "aria-label": "Business" }, ...d.books.map((x: any) => h("option", { value: x.id, selected: x.id === book }, `${x.name}${x.kind === "customer" ? " (customer)" : ""}`))) as HTMLSelectElement;
  pick.addEventListener("change", () => { book = pick.value; redo(); });
  const clients = d.clients.filter((c: any) => c.profile_id === book);
  root.append(h("header", { class: "page" }, h("h1", {}, "Invoices"), d.books.length ? pick : null, h("div", { class: "spacer" }),
    h("button", { class: "btn", onclick: () => editBook(b, redo) }, icon(b ? "edit" : "plus"), b ? "Business" : "Add business"),
    b ? h("button", { class: "btn", onclick: () => editClient(null, redo) }, icon("user"), "Client") : null,
    b && clients.length ? h("button", { class: "btn", onclick: () => editDraft(null, "quote", b, clients, redo) }, icon("file"), "Quote") : null,
    b && clients.length ? h("button", { class: "btn primary", onclick: () => editDraft(null, "invoice", b, clients, redo) }, icon("plus"), "Invoice") : null));
  if (!b) {
    root.append(empty("Add the business you invoice from: your own work, or a customer's you bill for. Each keeps its own clients and numbers."));
    return;
  }
  root.append(tabs([["papers", "Papers", "file"], ["clients", "Clients", "users"]], tab, (k) => { tab = k; redo(); }));
  const body = h("div", {}, busy());
  root.append(body);
  if (tab === "clients") {
    body.replaceChildren(clients.length
      ? card("Clients", "users", ...clients.map((c: any) => h("div", { class: "row" }, h("span", { class: "grow" }, c.name), h("span", { class: "small muted" }, c.email ?? ""),
          h("button", { class: "btn icon ghost", title: "Edit", "aria-label": "Edit", onclick: () => editClient(c, redo) }, icon("edit")))))
      : empty("No clients yet"));
    return;
  }
  const docs: any[] = await call("inv_docs", { profile_id: book });
  const owed = docs.reduce((a, x) => a + Math.max(0, x.owed.minor), 0);
  const tax = await call("inv_tax", { profile_id: book, from: `${new Date().getFullYear()}-01-01`, to: isoToday() }).catch(() => null);
  const overdue = docs.filter((x) => x.state === "overdue").length;
  body.replaceChildren(
    h("div", { class: "grid g3", style: "margin-bottom:14px" },
      card("Owed to you", "arrowDown", h("div", { class: "stat in" }, money({ minor: owed, currency: b.currency }, { whole: true }))),
      card("Overdue", "alert", h("div", { class: `stat${overdue ? " out" : ""}` }, String(overdue))),
      tax ? card("GST/HST charged this year", "tax", h("div", { class: "stat" }, money({ minor: tax.tax, currency: b.currency }, { whole: true })), h("div", { class: "small muted" }, "Owed to CRA, less your input tax credits")) : null,
      card("Spreadsheet", "download", h("button", { class: "btn", onclick: async () => {
        const p = await saveFile(`${b.name}-invoices-${isoToday()}.csv`, "CSV", ["csv"]);
        if (p) { const n = await call("inv_csv", { profile_id: book, path: p }); toast(`${n} saved`); }
      } }, icon("download"), "Export CSV"))),
    docs.length
      ? h("table", {}, h("thead", {}, h("tr", {}, h("th", {}, ""), h("th", {}, "No."), h("th", {}, "Client"), h("th", {}, "Date"), h("th", { class: "r" }, "Total"), h("th", { class: "r" }, "Owed"))),
          h("tbody", {}, ...docs.map((x) => {
            const [label, cls] = STATE[x.state] ?? [x.state, ""];
            return h("tr", { class: "click", onclick: () => open(x.id, b, clients, redo) },
              h("td", {}, h("span", { class: `tag ${cls}` }, label)),
              h("td", {}, x.number ?? (x.state === "template" ? `every ${x.recurrence}` : "—")),
              h("td", {}, x.client),
              h("td", { class: "muted" }, x.issued_on ? shortDate(x.issued_on) : x.next_on ? `next ${shortDate(x.next_on)}` : ""),
              h("td", { class: "r" }, money(x.kind === "credit" ? { ...x.total, minor: -x.total.minor } : x.total)),
              h("td", { class: "r" }, x.owed.minor > 0 ? money(x.owed) : x.owed.minor < 0 ? h("span", { class: "out" }, `${money({ ...x.owed, minor: -x.owed.minor })} to refund`) : ""));
          })))
      : empty("No invoices yet"));
}

async function editBook(b: any | null, done: () => void) {
  const name = h("input", { value: b?.name ?? "" }) as HTMLInputElement;
  const kind = h("select", {}, h("option", { value: "own", selected: b?.kind !== "customer" }, "My own work"), h("option", { value: "customer", selected: b?.kind === "customer" }, "A customer's business")) as HTMLSelectElement;
  const address = h("textarea", { rows: 3 }, b?.address ?? "") as HTMLTextAreaElement;
  const taxId = h("input", { value: b?.tax_id ?? "", placeholder: "123456789RT0001 (once registered)" }) as HTMLInputElement;
  const cur = h("input", { value: b?.currency ?? "CAD", maxlength: 3, style: "text-transform:uppercase" }) as HTMLInputElement;
  const prefix = h("input", { value: b?.prefix ?? "", placeholder: "optional, e.g. AB-" }) as HTMLInputElement;
  const terms = h("input", { inputmode: "numeric", value: String(b?.terms_days ?? 30) }) as HTMLInputElement;
  // Only one device numbers a business's papers, so two devices never use the same number.
  const numbering = b && !b.numbered_here ? h("div", { class: "row small" }, icon("info"), h("span", { class: "grow" }, "Papers for this business are numbered on your other device."),
    h("button", { class: "btn", onclick: async () => { await exec("invoice", { cmd: "take_numbering", profile_id: b.id }); toast("Numbered here from now on. Make sure the other device has synced first."); done(); } }, "Number here")) : null;
  await modal(b ? "Business" : "Add business", h("div", { class: "grid", style: "gap:8px" },
    h("div", { class: "grid g2" }, field("Name", name), field("Whose", kind)), field("Address", address),
    h("div", { class: "grid g2" }, field("GST/HST Reg. No.", taxId), field("Currency", cur)), h("div", { class: "grid g2" }, field("Number prefix", prefix), field("Days to pay", terms)),
    h("div", { class: "small muted" }, icon("info"), " Charge GST/HST only once registered; the number is printed on every invoice."), numbering),
    [{ label: "Save", primary: true, run: async () => {
      const id = b?.id ?? crypto.randomUUID();
      await exec("invoice", { cmd: "save_profile", profile: { id, name: name.value, kind: kind.value, address: address.value || null, tax_id: taxId.value || null, currency: cur.value.toUpperCase(), prefix: prefix.value, terms_days: Math.max(0, Math.min(365, Number(terms.value) || 30)) } });
      book = id;
      done();
    } }]);
}

async function editClient(c: any | null, done: () => void) {
  const name = h("input", { value: c?.name ?? "" }) as HTMLInputElement;
  const email = h("input", { type: "email", value: c?.email ?? "" }) as HTMLInputElement;
  const address = h("textarea", { rows: 3 }, c?.address ?? "") as HTMLTextAreaElement;
  await modal(c ? c.name : "New client", h("div", { class: "grid", style: "gap:8px" }, h("div", { class: "grid g2" }, field("Name", name), field("Email", email)), field("Address", address)),
    [{ label: "Save", primary: true, run: async () => {
      await exec("invoice", { cmd: "save_client", client: { id: c?.id ?? crypto.randomUUID(), profile_id: book, name: name.value, email: email.value || null, address: address.value || null } });
      done();
    } }]);
}

async function editDraft(p: any | null, kind: string, b: any, clients: any[], done: () => void) {
  const cur = b.currency, e = EXP_OF(cur);
  const client = h("select", {}, ...clients.map((c) => h("option", { value: c.id, selected: c.id === p?.client_id }, c.name))) as HTMLSelectElement;
  const issued = h("input", { type: "date", value: p?.issued_on ?? "" }) as HTMLInputElement;
  const due = h("input", { type: "date", value: p?.due_on ?? "" }) as HTMLInputElement;
  const notes = h("textarea", { rows: 2, placeholder: "Payment details, thanks…" }, p?.notes ?? "") as HTMLTextAreaElement;
  const rep = h("select", {}, h("option", { value: "" }, "Once"), ...["weekly", "monthly", "quarterly", "yearly"].map((r) => h("option", { value: r, selected: p?.recurrence === r }, r))) as HTMLSelectElement;
  const first = h("input", { type: "date", value: p?.next_on ?? isoToday() }) as HTMLInputElement;
  const list = h("div", { class: "grid", style: "gap:6px" });
  const totalEl = h("div", { class: "small", style: "text-align:right" });
  type Row = { d: HTMLInputElement; q: HTMLInputElement; u: HTMLInputElement; t: HTMLInputElement };
  const rows: Row[] = [];
  const read = () => rows.map((r) => ({ description: r.d.value, qty: r.q.value.trim() || "1", unit_minor: toMinor(r.u.value || "0", cur) ?? NaN, tax_bp: Math.round(Number(r.t.value.replace("%", "") || "0") * 100) }));
  // Not registered for GST/HST: new lines start at 0%.
  const defaultTax = b.tax_id ? "13" : "0";
  // Same rounding as the app: half away from zero, per line.
  const rnd = (x: number) => Math.sign(x) * Math.round(Math.abs(x));
  const update = () => {
    let sub = 0, tax = 0;
    for (const l of read()) { const n = rnd(Number(l.qty) * l.unit_minor); sub += n; tax += rnd((n * l.tax_bp) / 10000); }
    totalEl.textContent = Number.isFinite(sub + tax) ? `Subtotal ${money({ minor: sub, currency: cur })} · Tax ${money({ minor: tax, currency: cur })} · Total ${money({ minor: sub + tax, currency: cur })}` : "";
  };
  const add = (l?: any) => {
    const r: Row = {
      d: h("input", { placeholder: "What", "aria-label": "Description", value: l?.description ?? "", style: "flex:3" }) as HTMLInputElement,
      q: h("input", { placeholder: "Qty", "aria-label": "Quantity", value: l?.qty ?? "1", inputmode: "decimal", style: "width:60px" }) as HTMLInputElement,
      u: h("input", { placeholder: "Price", "aria-label": "Price", value: l ? (l.unit_minor / 10 ** e).toFixed(e) : "", inputmode: "decimal", style: "width:90px" }) as HTMLInputElement,
      t: h("input", { placeholder: "Tax %", "aria-label": "Tax percent", value: l ? String(l.tax_bp / 100) : defaultTax, inputmode: "decimal", style: "width:60px" }) as HTMLInputElement,
    };
    rows.push(r);
    const el = h("div", { style: "display:flex;gap:6px" }, r.d, r.q, r.u, r.t, h("button", { class: "btn icon ghost", "aria-label": "Remove line", onclick: () => { rows.splice(rows.indexOf(r), 1); el.remove(); update(); } }, icon("x")));
    [r.d, r.q, r.u, r.t].forEach((x) => x.addEventListener("input", update));
    list.append(el);
    update();
  };
  (p?.lines?.length ? p.lines : [undefined]).forEach(add);
  const isInvoice = (p?.kind ?? kind) === "invoice";
  await modal(p ? "Edit draft" : kind === "quote" ? "New quote" : "New invoice", h("div", { class: "grid", style: "gap:8px;min-width:560px" },
    h("div", { class: "grid g3" }, field("Client", client), field("Issued", issued), field("Due", due)),
    h("div", { class: "small muted" }, "Description · Qty · Price · Tax %"), list,
    h("div", { style: "display:flex;gap:8px;align-items:center" }, h("button", { class: "btn", onclick: () => add() }, icon("plus"), "Line"), h("span", { class: "spacer" }), totalEl),
    field("Notes", notes),
    isInvoice ? h("div", { class: "grid g2" }, field("Repeat", rep), field("First one on", first)) : null),
    [{ label: "Save draft", primary: true, run: async () => {
      const lines = read();
      if (lines.some((l) => !Number.isFinite(l.unit_minor))) { toast("Price: type a number like 85.00", true); return false; }
      if (lines.some((l) => !Number.isFinite(l.tax_bp) || l.tax_bp < 0 || l.tax_bp > 10000)) { toast("Tax: a percent like 13 or 0", true); return false; }
      await exec("invoice", { cmd: "save_draft", draft: {
        id: p?.id ?? crypto.randomUUID(), profile_id: book, client_id: client.value, kind: p?.kind ?? kind,
        issued_on: issued.value || null, due_on: due.value || null, notes: notes.value || null, lines,
        recurrence: isInvoice && rep.value ? rep.value : null, next_on: isInvoice && rep.value ? first.value : null,
      } });
      toast(isInvoice && rep.value ? "Saved. Drafts appear on each date." : "Draft saved");
      done();
    } }]);
}

async function open(id: string, b: any, clients: any[], done: () => void) {
  const p = await call("inv_paper", { id });
  const cur = p.currency;
  const M = (m: number) => money({ minor: m, currency: cur });
  const paid = p.payments.reduce((a: number, x: any) => a + x.amount, 0) + (p.credited ?? 0);
  const view = h("div", { class: "grid", style: "gap:6px;min-width:520px" },
    h("div", { class: "row" }, h("b", { class: "grow" }, p.to.name), h("span", { class: "muted small" }, [p.issued_on && `Issued ${shortDate(p.issued_on)}`, p.due_on && `due ${shortDate(p.due_on)}`].filter(Boolean).join(" · "))),
    ...p.lines.map((l: any) => h("div", { class: "row small" }, h("span", { class: "grow" }, l.description), h("span", { class: "muted" }, `${l.qty} × ${M(l.unit_minor)}${l.tax_bp ? ` + ${l.tax_bp / 100}%` : ""}`), h("span", { class: "amt" }, M(l.net)))),
    h("div", { class: "row", style: "border-top:1px solid var(--line);padding-top:6px" }, h("span", { class: "grow muted" }, "Tax"), h("span", { class: "amt" }, M(p.tax))),
    h("div", { class: "row" }, h("b", { class: "grow" }, "Total"), h("b", { class: "amt" }, M(p.total))),
    ...p.payments.map((x: any) => h("div", { class: "row small" }, icon(x.txn_id ? "link" : "check"), h("span", { class: "grow" }, `Paid ${shortDate(x.paid_on)}`), h("span", { class: "amt" }, M(-x.amount)),
      h("button", { class: "btn icon ghost", "aria-label": "Remove payment", title: "Remove payment", onclick: async () => { await exec("invoice", { cmd: "remove_payment", id: x.id }); done(); (document.querySelector(".modal-back .btn.ghost") as HTMLElement | null)?.click(); } }, icon("x")))));
  const act = (label: string, run: () => Promise<boolean | void>, primary = false) => ({ label, primary, run });
  const pdf = act("PDF", async () => {
    const path = await saveFile(`${p.number ?? "draft"}.pdf`, "PDF", ["pdf"]);
    if (path) { await call("inv_pdf", { id, path }); toast("PDF saved"); }
    return false;
  });
  const actions: any[] = [pdf];
  if (p.status === "draft" || p.status === "template") {
    actions.unshift(act("Delete", async () => { await exec("invoice", { cmd: "delete_draft", id }); done(); }));
    if (p.kind !== "credit") actions.push(act("Edit", async () => { editDraft(p, p.kind, b, clients, done); }));
    if (p.status === "draft") actions.push(act("Make final", async () => {
      const out = await call("inv_finalize", { id, on: isoToday() });
      toast(String(out.message).startsWith("conflict") ? out.message : `${out.message}: final. It can't change now; fix with a credit note.`);
      done();
    }, true));
  } else if (p.kind === "quote") {
    actions.push(act("Turn into invoice", async () => { await exec("invoice", { cmd: "convert_quote", quote_id: id, new_id: crypto.randomUUID() }); toast("Draft invoice made"); done(); }, true));
  } else if (p.kind === "invoice") {
    actions.push(act("Credit note", async () => { await exec("invoice", { cmd: "credit_note", invoice_id: id, new_id: crypto.randomUUID(), lines: null }); toast("Draft credit note made for the whole invoice: make it final, or delete it"); done(); }));
    if (paid < p.total) actions.push(act("Payment", async () => { await payment(p, done); }, true));
    if (paid > p.total) actions.push(act("Refund", async () => { await refund(p, paid - p.total, done); }, true));
  }
  await modal(`${p.number ?? (p.status === "template" ? "Repeating invoice" : "Draft")}`, view, actions);
}

/* Money given back after a credit note on a paid invoice. */
async function refund(p: any, due: number, done: () => void) {
  const cur = p.currency;
  const amount = h("input", { inputmode: "decimal", value: (due / 10 ** EXP_OF(cur)).toFixed(EXP_OF(cur)) }) as HTMLInputElement;
  const on = h("input", { type: "date", value: isoToday() }) as HTMLInputElement;
  await modal("Refund to client", h("div", { class: "grid g2" }, field("Amount", amount), field("On", on)),
    [{ label: "Record", primary: true, run: async () => {
      const m = toMinor(amount.value, cur);
      if (!m || m <= 0) { toast("Enter the amount", true); return false; }
      await exec("invoice", { cmd: "record_refund", id: crypto.randomUUID(), doc_id: p.id, paid_on: on.value, amount: { minor: m, currency: cur }, txn_id: null });
      toast("Refund recorded");
      done();
    } }]);
}

async function payment(p: any, done: () => void) {
  const cur = p.currency;
  const owed = p.total - (p.credited ?? 0) - p.payments.reduce((a: number, x: any) => a + x.amount, 0);
  const cands: any[] = await call("inv_candidates", { id: p.id });
  const amount = h("input", { inputmode: "decimal", value: (owed / 10 ** EXP_OF(cur)).toFixed(EXP_OF(cur)) }) as HTMLInputElement;
  const on = h("input", { type: "date", value: isoToday() }) as HTMLInputElement;
  const line = h("select", {}, h("option", { value: "" }, "Not linked"), ...cands.map((c) => h("option", { value: c.id }, `${shortDate(c.date)} · ${c.payee} · ${money({ minor: c.amount, currency: cur })}`))) as HTMLSelectElement;
  line.addEventListener("change", () => {
    const c = cands.find((x) => x.id === line.value);
    if (c) { amount.value = (Math.min(c.amount, owed) / 10 ** EXP_OF(cur)).toFixed(EXP_OF(cur)); on.value = c.date; }
  });
  await modal("Payment", h("div", { class: "grid", style: "gap:8px" }, field("Bank deposit", line), h("div", { class: "grid g2" }, field("Amount", amount), field("On", on))),
    [{ label: "Record", primary: true, run: async () => {
      const m = toMinor(amount.value, cur);
      if (!m || m <= 0) { toast("Enter the amount", true); return false; }
      await exec("invoice", { cmd: "record_payment", id: crypto.randomUUID(), doc_id: p.id, paid_on: on.value, amount: { minor: m, currency: cur }, txn_id: line.value || null });
      toast("Payment recorded");
      done();
    } }]);
}
