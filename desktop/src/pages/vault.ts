// Vault: backup, modules on/off, settings, keys, sync (preview).
import { call, exec, pickFolder, saveFile } from "../api";
import { busy, card, field, h, icon, isoToday, modal, money, tabs, toast } from "../ui";
import { refreshNav } from "../main";

let tab = "safety";

export default async function vault(root: HTMLElement) {
  const redo = () => { root.replaceChildren(); vault(root); };
  root.append(h("header", { class: "page" }, h("h1", {}, "Vault")));
  root.append(tabs([["safety", "Safety", "vault"], ["modules", "Modules", "list"], ["online", "Online", "globe"], ["settings", "Settings", "settings"]], tab, (k) => { tab = k; redo(); }));
  const body = h("div", {}, busy());
  root.append(body);
  await ({ safety: () => safety(body), modules: () => modules(body, redo), online: () => online(body), settings: () => settings(body, redo), devices: () => devices(body) } as Record<string, () => Promise<void>>)[tab]();
}

async function safety(body: HTMLElement) {
  const st = await call("status");
  const conflicts: any[] = await call("conflicts");
  const audit = await call("audit");
  const refused: any[] = await call("sync_refused").catch(() => []);
  const remember = h("input", { type: "checkbox", checked: st.remembered });
  remember.addEventListener("change", async () => { await call("remember", { on: remember.checked }); toast(remember.checked ? "This PC will open without the passphrase" : "Passphrase needed each time"); });
  body.replaceChildren(h("div", { class: "grid g2" },
    card("Backup", "download", h("div", { class: "small muted" }, "One encrypted file. Restores on any PC with your recovery secret."),
      h("button", { class: "btn primary", style: "margin-top:10px", onclick: async () => {
        const p = await saveFile(`LifeThrift-${isoToday()}.ltbackup`, "LifeThrift backup", ["ltbackup"]);
        if (!p) return;
        try { await call("backup", { path: p }); toast("Backup saved"); } catch (e) { toast(String(e), true); }
      } }, icon("download"), "Save backup")),
    card("Export", "file", h("div", { class: "small muted" }, "Your data is yours: a plain CSV of the last year."),
      h("button", { class: "btn", style: "margin-top:10px", onclick: async () => {
        const p = await saveFile(`LifeThrift-transactions-${isoToday()}.csv`, "CSV", ["csv"]);
        if (p) { await call("export_csv", { path: p }); toast("Exported"); }
      } }, icon("download"), "Export CSV")),
    card("Unlock", "lock", h("label", { style: "display:flex;gap:8px;align-items:center" }, remember, "Remember on this PC"),
      h("div", { class: "small muted" }, "Stored in Windows Credential Manager. Anyone using your Windows account could open LifeThrift."),
      h("button", { class: "btn", style: "margin-top:10px", onclick: changePass }, icon("key"), "Change passphrase")),
    card("History", audit.ok ? "check" : "alert",
      audit.ok
        ? h("div", { class: "small muted" }, `${audit.count} changes, each sealed to the one before. Checked when you unlocked: no sign of edits or removals.`)
        : h("div", {}, h("div", { class: "tag warn" }, "Check this"), h("div", { class: "small", style: "margin-top:6px" }, audit.warning ?? "History was changed"),
            h("div", { class: "small muted" }, "Restore a backup if you didn't expect this."),
            h("button", { class: "btn", style: "margin-top:10px", onclick: async () => { await call("audit_accept"); safety(body); } }, "I've checked it"))),
    refused.length ? card("Changes from other devices not applied", "alert",
      h("div", { class: "small muted" }, "These arrived but couldn't be applied here. Usually something was changed on both devices at once; redo it on this one if it's still needed."),
      ...refused.slice(-8).reverse().map((r: any) => h("div", { class: "row small" }, h("span", { class: "grow" }, `${r.what} · ${String(r.at).slice(0, 10)}`), h("span", { class: "muted" }, r.why)))) : null,
    card("Conflicts", "alert", ...(conflicts.length ? conflicts.map((c) => h("div", { class: "row" }, h("span", { class: "grow" }, `${c.entity} ${c.field}`),
      h("span", { class: "small" }, `here ${shown(c, c.local_json)} · other ${shown(c, c.remote_json)}`),
      h("button", { class: "btn", onclick: async () => { await exec("core", { cmd: "resolve_conflict", id: c.id, keep_local: true }); safety(body); } }, "Keep here"),
      h("button", { class: "btn", onclick: async () => { await exec("core", { cmd: "resolve_conflict", id: c.id, keep_local: false }); safety(body); } }, "Use other")))
      : [h("div", { class: "small muted" }, "None")])),
  ));
}

export async function changePass(current = "") {
  const c = h("input", { type: "password", autocomplete: "current-password", value: current });
  const a = h("input", { type: "password", autocomplete: "new-password" });
  const b = h("input", { type: "password", autocomplete: "new-password" });
  await modal("New passphrase", h("div", { class: "grid", style: "gap:8px" }, current ? null : field("Current passphrase or recovery secret", c), h("div", { class: "grid g2" }, field("New", a), field("Again", b))), [{ label: "Change", primary: true, run: async () => {
    if (a.value !== b.value) { toast("They don't match", true); return false; }
    await call("change_passphrase", { current: c.value, new: a.value });
    toast("Passphrase changed. Your recovery secret still works.");
  } }]);
}

/* Every place LifeThrift can reach, what it sends, and a switch. Off = nothing leaves. */
async function online(body: HTMLElement) {
  const o = await call("online_get");
  body.replaceChildren(card("Online services", "globe",
    h("div", { class: "small muted" }, "LifeThrift never listens and has no account. These are the only places it can reach."),
    ...o.services.map((x: any) => {
      const sw = h("input", { type: "checkbox", checked: x.on, "aria-label": x.label }) as HTMLInputElement;
      sw.addEventListener("change", async () => { await call("online_set", { key: x.key, on: sw.checked }); toast(sw.checked ? `${x.label} on` : `${x.label} off: nothing is sent`); });
      return h("div", { class: "row", style: "align-items:flex-start" }, sw,
        h("div", { class: "grow" }, h("div", {}, x.label), h("div", { class: "small muted" }, x.sends), h("div", { class: "small muted" }, x.hosts.join(" · "))));
    }),
    h("div", { class: "row" }, icon("phone"), h("span", { class: "grow small" }, "Phone"), h("span", { class: "small muted" }, o.phone_folder)),
    h("div", { class: "small muted", style: "margin-top:8px" }, `${o.sent_this_session} requests sent since LifeThrift opened`)));
}

async function modules(body: HTMLElement, redo: () => void) {
  const f: any[] = await call("features");
  body.replaceChildren(card("Modules", "list", h("div", { class: "small muted" }, "Turn off what you don't use. Your data stays; it just hides."),
    ...f.filter((x) => x.key !== "core").map((x) => {
      const sw = h("input", { type: "checkbox", checked: x.enabled, "aria-label": x.label });
      sw.addEventListener("change", async () => { await exec("core", { cmd: "set_module", module: x.key, enabled: sw.checked }); await refreshNav(); });
      return h("div", { class: "row" }, sw, h("span", { class: "grow" }, x.label), x.preview ? h("span", { class: "tag warn" }, "preview") : null);
    })));
  void redo;
}

/* Phone: a locked summary in a folder your cloud app syncs; receipts snapped on the phone come back the same way. */
async function phoneCard(redo: () => void): Promise<HTMLElement> {
  const p = await call("phone_get");
  const ask = (title: string) => new Promise<string | null>((done) => {
    const a = h("input", { type: "password", placeholder: "Phone passphrase", autocomplete: "new-password" }) as HTMLInputElement;
    const b = h("input", { type: "password", placeholder: "Again", autocomplete: "new-password" }) as HTMLInputElement;
    let got: string | null = null;
    modal(title, h("div", {}, a, b, h("div", { class: "small muted", style: "margin-top:6px" }, icon("info"), " You type this on the phone. Use a different one from your vault passphrase.")),
      [{ label: "Save", primary: true, run: () => {
        if (a.value.length < 12) { toast("At least 12 characters", true); return false; }
        if (a.value !== b.value) { toast("They don't match", true); return false; }
        got = a.value;
      } }]).then(() => done(got));
    setTimeout(() => a.focus(), 50);
  });
  const run = async (args: any, msg: string) => { try { await call("phone_set", args); toast(msg); redo(); } catch (e) { toast(String(e), true); } };
  if (!p.on) {
    return card("Phone", "phone",
      h("div", { class: "small muted" }, "Pick a folder your Google Drive, OneDrive, iCloud or Dropbox app syncs. Your phone opens a locked summary from it at ", h("b", {}, p.app_url), "."),
      h("button", { class: "btn primary", style: "margin-top:8px", onclick: async () => {
        const folder = await pickFolder(); if (!folder) return;
        const passphrase = await ask("Phone passphrase"); if (!passphrase) return;
        await run({ folder, passphrase }, "Summary saved for your phone");
      } }, icon("folder"), "Pick folder"));
  }
  const when = p.written ? new Date(p.written).toLocaleString("en-CA", { month: "short", day: "numeric", hour: "2-digit", minute: "2-digit" }) : "not yet";
  return card("Phone", "phone",
    h("div", { class: "row" }, icon("folder"), h("span", { class: "grow", style: "overflow:hidden;text-overflow:ellipsis;white-space:nowrap", title: p.folder }, p.folder)),
    h("div", { class: "row small muted" }, icon("refresh"), h("span", { class: "grow" }, `Updated ${when}`), p.received ? h("span", {}, icon("receipt"), ` ${p.received} from phone`) : null),
    !p.folder_ok ? h("div", { class: "note warn" }, icon("alert"), " The folder isn't there. Renamed or moved? Pick it again.")
      : p.error ? h("div", { class: "note warn" }, icon("alert"), ` Couldn't update the phone: ${p.error}`) : null,
    p.unreadable ? h("div", { class: "note warn" }, icon("alert"), ` ${p.unreadable} file${p.unreadable > 1 ? "s" : ""} in the folder won't open: an old passphrase, or not a receipt.`,
      h("button", { class: "btn ghost small", onclick: async () => { try { const r = await call("phone_set_aside"); toast(`${r.moved} moved to "LifeThrift unopened"`); redo(); } catch (e) { toast(String(e), true); } } }, "Move aside")) : null,
    h("div", { class: "row small" }, icon("phone"), h("span", { class: "grow" }, "On your phone, open ", h("b", {}, p.app_url)),
      h("button", { class: "btn ghost small", title: "Copy", onclick: async () => { try { await navigator.clipboard.writeText(p.app_url); toast("Copied"); } catch { toast(p.app_url); } } }, icon("copy"))),
    h("div", { class: "row", style: "margin-top:6px;flex-wrap:wrap" },
      h("button", { class: "btn", onclick: async () => { try { await call("phone_update"); toast("Updated"); redo(); } catch (e) { toast(String(e), true); } } }, icon("refresh"), "Update now"),
      h("button", { class: "btn ghost", onclick: async () => { const d = await pickFolder(); if (d) await run({ folder: d }, "Folder changed"); } }, icon("folder"), "Folder"),
      h("button", { class: "btn ghost", onclick: async () => { const pw = await ask("New phone passphrase"); if (pw) await run({ passphrase: pw }, "Changed. Unlock the phone with the new one."); } }, icon("key"), "Passphrase"),
      h("button", { class: "btn ghost", onclick: async () => { try { await call("phone_off"); toast("Phone link off; summary removed"); redo(); } catch (e) { toast(String(e), true); } } }, icon("x"), "Turn off")),
    h("div", { class: "small muted", style: "margin-top:6px" }, icon("lock"), ` Locked file: ${p.file}. Your cloud can't read it.`));
}

async function settings(body: HTMLElement, redo: () => void) {
  const s = await call("settings_get");
  const cur = h("select", {}, ...["CAD", "USD", "BDT", "EUR", "GBP", "INR"].map((c) => h("option", { value: c, selected: c === s.currency }, c)));
  cur.addEventListener("change", async () => {
    await call("settings_set", { base_currency: cur.value });
    // Amounts in other currencies need a rate, or they're left out of totals.
    try { const r = await call("fx_refresh"); toast(`Saved. ${r.updated} exchange rates updated.`); }
    catch { toast("Saved. Update exchange rates so accounts in other currencies still count.", true); }
  });
  const pace = h("select", {}, ...[["60", "Every hour"], ["15", "Every 15 min (free plans)"], ["5", "Every 5 min (paid)"], ["1", "Every minute (paid)"]].map(([v, l]) => h("option", { value: v, selected: String(s.quote_pace?.every_min ?? 15) === v }, l)));
  pace.addEventListener("change", async () => { await call("settings_set", { quote_pace: { every_min: Number(pace.value), background: false } }); toast("Saved"); });
  body.replaceChildren(h("div", { class: "grid g2" },
    card("Main currency", "wallet", cur, h("button", { class: "btn ghost", style: "margin-top:8px", onclick: async () => { try { const r = await call("fx_refresh"); toast(`${r.updated} rates from the Bank of Canada`); } catch (e) { toast(String(e), true); } } }, icon("refresh"), "Update exchange rates")),
    card("Watch a folder", "folder",
      h("div", { class: "small muted" }, "New statements and receipts saved here get offered for import. Nothing imports without a click."),
      h("div", { class: "row" }, h("span", { class: "grow", style: "overflow:hidden;text-overflow:ellipsis;white-space:nowrap" }, s.watch_folder || "Off"),
        h("button", { class: "btn", onclick: async () => { const d = await pickFolder(); if (!d) return; try { await call("settings_set", { watch_folder: d }); toast("Watching"); redo(); } catch (e) { toast(String(e), true); } } }, icon("folder"), s.watch_folder ? "Change" : "Pick"),
        s.watch_folder ? h("button", { class: "btn ghost", onclick: async () => { await call("settings_set", { watch_folder: "" }); redo(); } }, icon("x"), "Stop") : null)),
    card("Emails in Downloads", "mail",
      (() => {
        const sw = h("input", { type: "checkbox", checked: !!s.watch_downloads, "aria-label": "Pick up emails saved to Downloads" }) as HTMLInputElement;
        sw.addEventListener("change", async () => {
          try { await call("settings_set", { watch_downloads: sw.checked }); toast(sw.checked ? "On: new .eml / .msg in Downloads" : "Off"); } catch (e) { sw.checked = !sw.checked; toast(String(e), true); }
        });
        return h("label", { class: "row" }, sw, h("span", { class: "grow" }, "Pick up emails I save to Downloads"));
      })(),
      h("div", { class: "small muted" }, "Off by default. Only .eml / .msg saved after you turn it on. Nothing leaves this computer.")),
    await phoneCard(redo),
    card("Price updates", "clock", pace, h("div", { class: "small muted", style: "margin-top:6px" }, "Only while markets are open and the app is running.")),
    card("Price services", "key", h("div", { class: "small muted" }, "Your own free key. LifeThrift has no server; prices come straight to you."),
      ...s.quote_keys.map((k: any) => {
        const inp = h("input", { type: "password", placeholder: k.set ? "•••••• saved" : "Paste key", style: "flex:1" });
        return h("div", { class: "row" }, h("span", { style: "width:170px" }, k.label, h("div", { class: "small muted" }, k.free_plan)), inp,
          h("button", { class: "btn", title: "Save key", onclick: async () => {
            if (!inp.value.trim()) return toast(k.set ? "Paste a new key to replace the saved one" : "Paste a key first", true);
            try { await call("settings_set", { provider: k.id, key: inp.value }); toast("Key saved"); redo(); } catch (e) { toast(String(e), true); }
          } }, icon("check")),
          k.set ? h("button", { class: "btn ghost", title: "Remove key", onclick: async () => { await call("settings_set", { provider: k.id, key: "", remove: true }); toast("Key removed"); redo(); } }, icon("x")) : null);
      }))));
}

async function devices(body: HTMLElement) {
  body.replaceChildren(card("Sync between your devices", "sync",
    h("div", { class: "note warn" }, icon("alert"), "Preview. The encryption hasn't had an outside review yet."),
    h("div", { class: "small muted", style: "margin:8px 0" }, "Pick a folder your devices share (OneDrive, a USB stick, a NAS). Only encrypted files go there."),
    h("button", { class: "btn", onclick: async () => {
      const folder = await pickFolder();
      if (!folder) return;
      try { const r = await call("sync_now", { folder, force: true }); toast(`Sent ${r.pushed} · received ${r.applied}${r.conflicts ? ` · ${r.conflicts} to decide` : ""}`); } catch (e) { toast(String(e), true); }
    } }, icon("sync"), "Sync with a folder")));
}

/** A conflict value: money for amount fields, plain text otherwise. */
function shown(c: any, json: string): string {
  let v: unknown = json;
  try { v = JSON.parse(json); } catch { /* raw text */ }
  if (String(c.field).includes("amount") && typeof v === "object" && v && "minor" in (v as any)) return money(v as any);
  if (String(c.field).includes("amount") && typeof v === "number") return money({ minor: v, currency: c.currency ?? "CAD" });
  return String(v ?? "");
}
