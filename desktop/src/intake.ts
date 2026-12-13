// One way in for files: drop anywhere in the window, paste a screenshot, or a
// new file shows up in the watched folder. Each goes to the right importer.
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { listen } from "@tauri-apps/api/event";
import { call } from "./api";
import { go } from "./main";
import { h, icon, toast } from "./ui";
import { emailSummary, importFile } from "./pages/capture";

let unlocked = () => false;

export function startIntake(isUnlocked: () => boolean) {
  unlocked = isUnlocked;
  const veil = h("div", { class: "drop-veil", "aria-hidden": "true" },
    h("div", {}, icon("upload"), h("b", {}, "Drop to import"), h("span", { class: "small" }, "Statements, screenshots, receipts, emails, broker files")));
  document.body.append(veil);
  // If drag-and-drop can't start, the buttons and paste still work.
  try { watchDrops(veil); } catch (e) { console.warn("drop import off:", e); }
  document.addEventListener("paste", onPaste);
  listen<{ path: string; kind: string; guess?: string }[]>("inbox", (e) => {
    const files = e.payload;
    const name = files[0].path.split(/[\\/]/).pop();
    toast(files.length === 1 ? `New file: ${name}` : `${files.length} new files in your folder`, false,
      { label: "Import", icon: "inbox", run: () => queue(files.map((f) => f.path)) });
  }).catch(() => {});
  // Receipts snapped on the phone: already read and waiting in review.
  listen<number>("phone", (e) => {
    toast(`${e.payload} receipt${e.payload > 1 ? "s" : ""} from your phone`, false, { label: "Review", icon: "receipt", run: () => go("capture") });
  }).catch(() => {});
  // Emails saved to Downloads from any mail app: say what they hold, add them only when the person presses Add
  // (any page can drop a file into Downloads, so a file alone never changes the vault).
  listen<string[]>("inbox_email", async (e) => {
    if (!unlocked()) return;
    const found: { path: string; what: string[] }[] = [];
    for (const path of e.payload.slice(0, 20)) {
      try {
        const r = await call<{ found: string[] }>("email_import", { path });
        if (r.found.length) found.push({ path, what: r.found });
      } catch { /* not a money email */ }
    }
    const all = found.flatMap((f) => f.what);
    if (!all.length) return;
    toast(all.slice(0, 2).join(" · ") + (all.length > 2 ? ` +${all.length - 2}` : ""), false, {
      label: "Add", icon: "plus", run: async () => {
        for (const f of found) { try { emailSummary(await call("email_import", { path: f.path, save: true })); } catch (err) { toast(String(err), true); } }
      },
    });
  }).catch(() => {});
}

function watchDrops(veil: HTMLElement) {
  getCurrentWebview().onDragDropEvent((e) => {
    const p = e.payload;
    if (p.type === "over" || p.type === "enter") veil.classList.toggle("on", unlocked());
    else if (p.type === "leave") veil.classList.remove("on");
    else if (p.type === "drop") {
      veil.classList.remove("on");
      if (!unlocked()) return toast("Unlock first", true);
      queue(p.paths);
    }
  }).catch((e) => console.warn("drop import off:", e));
}

async function onPaste(e: ClipboardEvent) {
  {
    if (!unlocked()) return;
    const t = e.target as HTMLElement;
    if (t && (t.tagName === "INPUT" || t.tagName === "TEXTAREA" || t.isContentEditable)) return;
    const item = [...(e.clipboardData?.items ?? [])].find((i) => i.type.startsWith("image/"));
    if (!item) {
      // Email text copied from Gmail, Yahoo, Outlook.com… (or "View raw message").
      const text = e.clipboardData?.getData("text/plain") ?? "";
      if (text.length < 30 || !/\$\s?\d/.test(text)) return;
      e.preventDefault();
      try {
        // Show what it found; save only when the person presses Add.
        const r = await call<{ found: string[] }>("email_text", { text });
        if (!r.found.length) return toast("Nothing to add from that text");
        toast(r.found.slice(0, 2).join(" · ") + (r.found.length > 2 ? ` +${r.found.length - 2}` : ""), false,
          { label: "Add", icon: "plus", run: async () => { try { emailSummary(await call("email_text", { text, save: true })); } catch (err) { toast(String(err), true); } } });
      } catch (err) { toast(String(err), true); }
      return;
    }
    e.preventDefault();
    const blob = item.getAsFile();
    if (!blob) return;
    const b64 = await blobB64(blob);
    try {
      const { path } = await call<{ path: string }>("stage_paste", { b64 });
      await importFile(path, { kind: "ask" });
    } catch (err) { toast(String(err), true); }
  }
}

async function queue(paths: string[]) {
  for (const p of paths.slice(0, 20)) await importFile(p);
}

function blobB64(b: Blob): Promise<string> {
  return new Promise((ok, bad) => {
    const r = new FileReader();
    r.onload = () => ok(String(r.result).split(",")[1] ?? "");
    r.onerror = () => bad(r.error);
    r.readAsDataURL(b);
  });
}
