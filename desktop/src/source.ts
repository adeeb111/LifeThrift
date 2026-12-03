// Source explorer: tap any transaction to see where the number came from —
// the original bank text, the file and row, whether that file added up, and
// any receipt matched to it. Opens the original file on request.
import { call } from "./api";
import { amt, h, icon, modal, money, shortDate, toast } from "./ui";

export async function showSource(id: string) {
  let s: any;
  try { s = await call("source", { id }); } catch (e) { return toast(String(e), true); }
  const row = (ic: string, k: string, v: Node | string | null) => v === null ? null : h("div", { class: "row" }, icon(ic), h("span", { class: "muted", style: "width:110px" }, k), h("span", { class: "grow" }, v));
  const f = s.file;
  const check = f?.adds_up === true ? h("span", { class: "tag ok" }, icon("check"), "adds up")
    : f?.adds_up === false ? h("span", { class: "tag warn" }, icon("alert"), "doesn't add up") : null;
  const raw = [s.raw_memo, s.raw_payee].filter(Boolean).join(" · ");
  const body = h("div", { class: "grid", style: "gap:4px" },
    h("div", { class: "src-head" }, h("div", {}, h("div", { class: "small muted" }, shortDate(s.posted_on)), h("b", {}, s.shown_as || "—")), amt(s.amount)),
    row("file", "Bank wrote", raw ? h("code", { class: "raw" }, raw) : "—"),
    row("tag", "Category", s.is_transfer ? "Transfer (not spending)" : s.category ?? "None yet"),
    row("upload", "Came from", s.how_added),
    f ? row("file", "File", h("span", {}, f.file_name ?? "(no name)", f.row ? h("span", { class: "small muted" }, ` · row ${f.row}`) : null)) : null,
    f?.period ? row("calendar", "Covers", h("span", {}, `${shortDate(f.period[0])} – ${shortDate(f.period[1])} `, check)) : null,
    f?.opening && f?.closing ? row("bank", "Balances", `${money(f.opening)} → ${money(f.closing)}`) : null,
    f ? row("clock", "Imported", shortDate(f.imported_at.slice(0, 10))) : null,
    s.receipt ? row("receipt", "Receipt", h("span", {}, `${s.receipt.merchant ?? "Receipt"} · ${money(s.receipt.total)}`)) : null,
    s.status === "void" ? h("div", { class: "note warn" }, icon("x"), "Removed as a duplicate. It doesn't count in totals.") : null,
  );
  const actions: { label: string; primary?: boolean; run: () => Promise<boolean | void> }[] = [];
  const docId = s.receipt?.document_id ?? f?.document_id;
  if (f?.document_id) actions.push({ label: "Open statement", run: () => openDoc(f.document_id).then(() => false) });
  if (s.receipt?.document_id) actions.push({ label: "Open receipt", primary: !f?.document_id, run: () => openDoc(s.receipt.document_id).then(() => false) });
  if (!docId) body.append(h("div", { class: "small muted" }, "The original file wasn't kept for this one (imported before files were saved)."));
  await modal("Where this came from", body, actions);
}

async function openDoc(id: string) {
  try {
    const d = await call<{ file_name: string; data_b64: string }>("document", { id });
    const bin = Uint8Array.from(atob(d.data_b64), (c) => c.charCodeAt(0));
    const ext = (d.file_name ?? "").split(".").pop()?.toLowerCase() ?? "";
    const type = ext === "pdf" ? "application/pdf" : ["png", "jpg", "jpeg", "webp"].includes(ext) ? `image/${ext === "jpg" ? "jpeg" : ext}` : "application/octet-stream";
    const url = URL.createObjectURL(new Blob([bin], { type }));
    // PDFs and pictures show as they are; bank exports (CSV, OFX, text) as text; anything else can't be previewed.
    const textual = ["csv", "ofx", "qfx", "qbo", "txt", "eml"].includes(ext);
    const view = type === "application/pdf" ? h("iframe", { src: url, class: "doc-view", title: d.file_name })
      : type.startsWith("image/") ? h("img", { src: url, class: "doc-view", alt: d.file_name })
      : textual ? h("pre", { class: "doc-view", style: "white-space:pre-wrap;overflow:auto;max-height:60vh" }, new TextDecoder().decode(bin).slice(0, 200_000))
      : h("div", { class: "note" }, icon("info"), "This file type can't be previewed here. It's kept safely in your vault.");
    await modal(d.file_name ?? "Original", view, []);
    URL.revokeObjectURL(url);
  } catch (e) { toast(String(e), true); }
}
