import { h, icon } from "../ui";
import type { Snapshot } from "../snapshot";
import { seal, RECEIPT } from "../lock";
import { app_ } from "../main";

type Sent = { name: string; at: string };
const load = (): Sent[] => { try { return JSON.parse(localStorage.getItem("sent") ?? "[]"); } catch { return []; } };
const keep = (x: Sent[]) => { try { localStorage.setItem("sent", JSON.stringify(x.slice(0, 30))); } catch { /* private mode */ } };

/** Phone photos are big and may be HEIC: send a 1600px JPEG instead (smaller upload, any PC can read it). */
async function shrink(f: File): Promise<Uint8Array> {
  try {
    const bmp = await createImageBitmap(f);
    const s = Math.min(1, 1600 / Math.max(bmp.width, bmp.height));
    const c = document.createElement("canvas");
    c.width = Math.round(bmp.width * s); c.height = Math.round(bmp.height * s);
    c.getContext("2d")!.drawImage(bmp, 0, 0, c.width, c.height);
    const blob = await new Promise<Blob | null>((ok) => c.toBlob(ok, "image/jpeg", 0.85));
    if (blob) return new Uint8Array(await blob.arrayBuffer());
  } catch { /* fall back to the original */ }
  return new Uint8Array(await f.arrayBuffer());
}

/** Hand the sealed file to the phone's share sheet: "Save to Files" / Drive / OneDrive, into the same folder. */
async function hand(file: File): Promise<boolean> {
  if (navigator.canShare?.({ files: [file] })) {
    try { await navigator.share({ files: [file] }); return true; } catch (e) { if ((e as Error).name === "AbortError") return false; }
  }
  const a = h("a", { href: URL.createObjectURL(file), download: file.name });
  a.click();
  setTimeout(() => URL.revokeObjectURL(a.href), 10_000);
  return true;
}

// Snap: the camera is the first thing; each photo is sealed here and saved to your folder for the PC to read.
export default function snap(s: Snapshot): HTMLElement {
  const cam = h("input", { type: "file", accept: "image/*", capture: "environment", hidden: true }) as HTMLInputElement;
  const list = h("div", { class: "group" });
  const status = h("p", { class: "hint center", role: "status" });
  const got = new Set(s.received ?? []);
  const draw = () => {
    const sent = load();
    list.hidden = !sent.length;
    list.replaceChildren(...sent.map((x) => {
      const on = got.has(x.name);
      return h("div", { class: "list-row" },
        h("span", { class: "muted" }, icon("receipt")), h("span", { class: "grow" }, `Receipt ${new Date(x.at).toLocaleTimeString("en-CA", { hour: "2-digit", minute: "2-digit" })}`,
          h("div", { class: "small muted" }, new Date(x.at).toLocaleDateString("en-CA", { month: "short", day: "numeric" }))),
        h("span", { class: `tag ${on ? "added" : "waiting"}` }, icon(on ? "check" : "clock", 14), on ? "On PC" : "Waiting for PC"));
    }));
  };
  cam.addEventListener("change", async () => {
    const f = cam.files?.[0];
    cam.value = "";
    const k = app_.key();
    if (!f || !k) return;
    status.replaceChildren(icon("lock", 14), " Sealing…");
    const at = new Date();
    const p = (n: number) => String(n).padStart(2, "0");
    const name = `receipt-${at.getFullYear()}${p(at.getMonth() + 1)}${p(at.getDate())}-${p(at.getHours())}${p(at.getMinutes())}${p(at.getSeconds())}.ltreceipt`;
    const sealed = await seal(k, RECEIPT, await shrink(f));
    const file = new File([sealed as Uint8Array<ArrayBuffer>], name, { type: "application/octet-stream" });
    if (await hand(file)) {
      keep([{ name, at: at.toISOString() }, ...load()]);
      status.replaceChildren(icon("folder", 14), " Save it in your LifeThrift folder");
    } else status.replaceChildren();
    draw();
  });
  draw();
  if (!app_.key()) {
    return h("div", { class: "empty" }, icon("lock", 40),
      h("p", {}, app_.sample() ? "Open your own summary to send receipts" : "Unlock first"),
      h("button", { class: "primary", onclick: app_.refresh }, icon("folder-open", 18), " Open summary"));
  }
  return h("div", {}, cam,
    h("button", { class: "snap-big", onclick: () => cam.click() }, icon("camera", 34), h("span", {}, "Snap a receipt")),
    h("p", { class: "hint center" }, icon("lock", 14), " Sealed here. Save it to your LifeThrift folder."),
    load().length ? h("h2", {}, "Sent") : null, list, status);
}
