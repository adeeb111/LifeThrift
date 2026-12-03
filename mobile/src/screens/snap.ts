import { h, icon } from "../ui";
import type { Snapshot } from "../snapshot";
import { seal, RECEIPT } from "../lock";
import { app_ } from "../main";

// "shared": handed to the share sheet (Drive / OneDrive / Files); "downloaded": in this phone's Downloads.
type Sent = { name: string; at: string; via?: "shared" | "downloaded"; onPc?: boolean };
const load = (): Sent[] => { try { return JSON.parse(localStorage.getItem("sent") ?? "[]"); } catch { return []; } };
const keep = (x: Sent[]) => { try { localStorage.setItem("sent", JSON.stringify(x.slice(0, 30))); } catch { /* private mode */ } };

/** Phone photos are big and may be HEIC: send a JPEG at most 1600px (smaller upload, any PC reads it). */
async function shrink(f: File): Promise<Uint8Array> {
  try {
    // Decode already scaled down and turned upright, so a 48 MP photo doesn't run the phone out of memory.
    const bmp = await createImageBitmap(f, { imageOrientation: "from-image", resizeWidth: 1600, resizeQuality: "high" });
    const s = Math.min(1, 1600 / Math.max(bmp.width, bmp.height));
    const c = document.createElement("canvas");
    c.width = Math.round(bmp.width * s); c.height = Math.round(bmp.height * s);
    c.getContext("2d")!.drawImage(bmp, 0, 0, c.width, c.height);
    bmp.close();
    const blob = await new Promise<Blob | null>((ok) => c.toBlob(ok, "image/jpeg", 0.85));
    if (blob) return new Uint8Array(await blob.arrayBuffer());
  } catch { /* fall back to the original */ }
  return new Uint8Array(await f.arrayBuffer());
}

function fileName(at: Date): string {
  const p = (n: number) => String(n).padStart(2, "0");
  const rnd = [...crypto.getRandomValues(new Uint8Array(2))].map((b) => b.toString(16).padStart(2, "0")).join("");
  return `receipt-${at.getFullYear()}${p(at.getMonth() + 1)}${p(at.getDate())}-${p(at.getHours())}${p(at.getMinutes())}${p(at.getSeconds())}-${rnd}.ltreceipt`;
}

// Snap: the camera first; each photo is sealed here, then saved to your LifeThrift folder for the PC to read.
export default function snap(s: Snapshot): HTMLElement {
  if (!app_.key()) {
    return h("div", { class: "empty" }, icon("lock", 40),
      h("p", {}, app_.sample() ? "Open your own summary to send receipts" : "Unlock first"),
      h("button", { class: "primary", onclick: app_.refresh }, icon("folder-open", 18), " Open summary"));
  }
  const cam = h("input", { type: "file", accept: "image/*", capture: "environment", hidden: true }) as HTMLInputElement;
  const got = new Set(s.received ?? []);
  const bad = new Set(s.unreadable ?? []);
  const sentBox = h("div", {});
  const action = h("div", { role: "status" }, h("p", { class: "hint center" }, icon("lock", 14), " Sealed here, then saved to your LifeThrift folder."));
  // Once the PC has confirmed a receipt, remember it here: the PC's list is short and resets if the link is redone.
  const seen = load();
  if (seen.some((x) => got.has(x.name) && !x.onPc)) keep(seen.map((x) => (got.has(x.name) ? { ...x, onPc: true } : x)));
  const draw = () => {
    const sent = load();
    sentBox.replaceChildren(...(sent.length ? [h("h2", {}, "Sent"), h("div", { class: "group" }, ...sent.map((x) => {
      const [cls, ic, label] = got.has(x.name) || x.onPc ? ["added", "check", "On PC"]
        : bad.has(x.name) ? ["bad", "alert-triangle", "PC couldn't open it: snap again"]
        : x.via === "downloaded" ? ["downloaded", "folder", "In Downloads: move it"]
        : ["waiting", "clock", "Waiting for PC"];
      return h("div", { class: "list-row" },
        h("span", { class: "muted" }, icon("receipt")), h("span", { class: "grow" }, `Receipt ${new Date(x.at).toLocaleTimeString("en-CA", { hour: "2-digit", minute: "2-digit" })}`,
          h("div", { class: "small muted" }, new Date(x.at).toLocaleDateString("en-CA", { month: "short", day: "numeric" }))),
        h("span", { class: `tag ${cls}` }, icon(ic, 14), label));
    }))] : []));
  };
  // Sharing has to start from a tap, so sealing ends with a button rather than opening the sheet by itself.
  const ready = (file: File, at: Date) => {
    const save = h("button", { class: "primary", onclick: async () => {
      let via: Sent["via"] = "shared";
      if (navigator.canShare?.({ files: [file] })) {
        try { await navigator.share({ files: [file] }); } catch (e) { if ((e as Error).name === "AbortError") return; via = "downloaded"; }
      } else via = "downloaded";
      if (via === "downloaded") {
        const a = h("a", { href: URL.createObjectURL(file), download: file.name });
        a.click();
        setTimeout(() => URL.revokeObjectURL(a.href), 10_000);
      }
      keep([{ name: file.name, at: at.toISOString(), via }, ...load()]);
      action.replaceChildren(h("p", { class: "hint center" }, icon(via === "shared" ? "check" : "folder", 14),
        via === "shared" ? " Done. Your PC picks it up from the folder." : " Saved to Downloads. Move it to your LifeThrift folder."));
      draw();
    } }, icon("folder", 18), " Save to LifeThrift folder");
    action.replaceChildren(h("div", { class: "save-row" }, save));
    save.focus();
  };
  cam.addEventListener("change", async () => {
    const f = cam.files?.[0];
    cam.value = "";
    const k = app_.key();
    if (!f || !k) return;
    action.replaceChildren(h("p", { class: "hint center" }, icon("lock", 14), " Sealing…"));
    try {
      const at = new Date();
      const sealed = await seal(k, RECEIPT, await shrink(f));
      ready(new File([sealed as Uint8Array<ArrayBuffer>], fileName(at), { type: "application/octet-stream" }), at);
    } catch {
      action.replaceChildren(h("p", { class: "hint center warn" }, icon("alert-triangle", 14), " Couldn't seal that photo. Try again."));
    }
  });
  draw();
  return h("div", {}, cam,
    h("button", { class: "snap-big", onclick: () => cam.click() }, icon("camera", 34), h("span", {}, "Snap a receipt")),
    action, sentBox);
}
