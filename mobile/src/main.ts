// LifeThrift on the phone: its own screens, built for a thumb. Glance and capture;
// the PC stays the home base. Data arrives as one locked file the PC writes to a
// folder your cloud app syncs (see lock.ts); there is no LifeThrift server.
import "./styles.css";
import { h, icon } from "./ui";
import { demo, type Snapshot } from "./snapshot";
import { derive, open, peek, sameSalt, SUMMARY, type PhoneKey } from "./lock";
import * as store from "./store";
import today from "./screens/today";
import spending from "./screens/spending";
import snap from "./screens/snap";
import needs from "./screens/needs";
import settings from "./screens/settings";

const app = document.getElementById("app")!;
let snapshot: Snapshot = demo;
let key: PhoneKey | null = null;
let sample = false;
let current = "today";

const TABS: [string, string, string][] = [
  ["today", "house", "Today"],
  ["spending", "chart-no-axes-column", "Spending"],
  ["snap", "camera", "Snap"],
  ["needs", "bell", "Needs you"],
  ["settings", "settings", "Settings"],
];
const TITLES: Record<string, string> = { today: "Today", spending: "Spending", snap: "Snap", needs: "Needs you", settings: "Settings" };

function theme() {
  const dark = document.documentElement.dataset.theme !== "dark";
  document.documentElement.dataset.theme = dark ? "dark" : "light";
  try { localStorage.setItem("theme", dark ? "dark" : "light"); } catch { /* private mode */ }
}

export const app_ = {
  key: () => (sample ? null : key),
  sample: () => sample,
  refresh: () => pickFile(),
  lock: async () => { await store.forgetKey(); key = null; start(); },
  forget: async () => { await store.forgetAll(); try { localStorage.removeItem("sent"); } catch { /* */ } key = null; start(); },
  theme,
};

function screen(k: string): HTMLElement {
  switch (k) {
    case "spending": return spending(snapshot);
    case "snap": return snap(snapshot);
    case "needs": return needs(snapshot);
    case "settings": return settings(snapshot);
    default: return today(snapshot);
  }
}

export function go(k: string) {
  current = k;
  render();
}

/** A screen pushed on top (iOS/Android style), with a back arrow. The phone's back gesture closes it too. */
export function push(body: HTMLElement, title: string) {
  // The screen underneath can't be reached while this one is open.
  const close = () => { page.remove(); app.inert = false; opener?.focus(); };
  const opener = document.activeElement as HTMLElement | null;
  const back = h("button", { class: "back", "aria-label": "Back", onclick: () => history.back() }, icon("chevron-left", 24), "Back");
  const page = h("div", { class: "page pushed", role: "dialog", "aria-label": title },
    h("header", { class: "bar-top" }, back, h("span", { class: "title-sm" }, title)),
    h("main", {}, body));
  document.body.append(page);
  app.inert = true;
  history.pushState({ pushed: true }, "");
  const pop = () => { window.removeEventListener("popstate", pop); close(); };
  window.addEventListener("popstate", pop);
  back.focus();
}

function render() {
  const badge = snapshot.needs.length;
  app.replaceChildren(
    h("div", { class: "page" },
      h("header", { class: "large" }, h("h1", {}, TITLES[current]), sample ? h("span", { class: "tag" }, "Sample") : null),
      h("main", {}, screen(current))),
    h("nav", { class: "tabbar", "aria-label": "Sections" }, ...TABS.map(([k, ic, label]) =>
      h("button", { class: `tab ${k === current ? "on" : ""} ${k === "snap" ? "snap" : ""}`, "aria-label": label, "aria-current": k === current ? "page" : null, onclick: () => go(k) },
        h("span", { class: "ic" }, icon(ic, k === "snap" ? 26 : 22), k === "needs" && badge ? h("i", { class: "dot" }, String(badge)) : null),
        h("span", { class: "lbl" }, label)))));
}

async function show(file: Uint8Array, k: PhoneKey) {
  const s = JSON.parse(new TextDecoder().decode(await open(k, file, SUMMARY))) as Snapshot;
  if (s.version !== 1 || !s.today || !s.why || !s.spending) throw new Error("This summary is from a newer LifeThrift. Update the app on this phone.");
  snapshot = { ...s, needs: s.needs ?? [], recent: s.recent ?? [] };
  key = k;
  // A refresh keeps you where you were; opening for the first time starts on Today.
  if (sample || !snapshot.made_at || snapshot === demo) current = "today";
  sample = false;
  render();
}

/** The phone's file picker reaches Drive, OneDrive, iCloud and Dropbox through their own apps. */
function pickFile() {
  // No `accept`: phones grey out file types they don't know (.ltphone).
  const inp = h("input", { type: "file", hidden: true }) as HTMLInputElement;
  inp.addEventListener("change", async () => {
    const f = inp.files?.[0];
    inp.remove();
    if (!f) return;
    try {
      // Check the header before reading a possibly large wrong file.
      if (peek(new Uint8Array(await f.slice(0, 64).arrayBuffer())).kind !== SUMMARY) throw new Error("That's a receipt file. Pick LifeThrift.ltphone.");
      if (f.size > 20 * 1024 * 1024) throw new Error("That file is too big to be a summary.");
    } catch (e) {
      return toast((e as Error).message);
    }
    const b = new Uint8Array(await f.arrayBuffer());
    if (key && sameSalt(key, peek(b))) {
      try { await show(b, key); await store.putFile(b); await store.clearPending(); return toast("Updated"); } catch { /* fall through to passphrase */ }
    }
    // Kept until it opens, so a reload asks again instead of quietly showing the older summary.
    await store.putPending(b);
    lockScreen(b, !!key);
  });
  document.body.append(inp);
  inp.click();
}

function toast(msg: string) {
  const t = h("div", { class: "toast", role: "status" }, msg);
  document.body.append(t);
  setTimeout(() => t.remove(), 3000);
}

/** First visit: how to get the summary here. Three short steps, icons first. */
function welcome() {
  const step = (ic: string, text: string) => h("div", { class: "step" }, h("span", { class: "muted" }, icon(ic, 20)), h("span", {}, text));
  app.replaceChildren(h("div", { class: "lock" },
    h("img", { src: "./logo.png", alt: "" }), h("h1", {}, "LifeThrift"),
    h("p", { class: "muted" }, "Your money, from your PC"),
    h("div", { class: "steps" },
      step("monitor", "PC: Vault › Settings › Phone"),
      step("cloud", "Pick a folder your cloud app syncs"),
      step("smartphone", "Here: open LifeThrift.ltphone")),
    h("button", { class: "primary", onclick: pickFile }, icon("folder-open", 18), " Open summary"),
    h("button", { class: "link", onclick: () => { sample = true; snapshot = demo; render(); } }, "See a sample"),
    h("p", { class: "hint center" }, icon("shield", 14), " Locked on your PC, opened only on this phone")));
}

function lockScreen(file: Uint8Array, changed = false) {
  const inp = h("input", { type: "password", placeholder: "Phone passphrase", "aria-label": "Phone passphrase", autocomplete: "current-password" }) as HTMLInputElement;
  const remember = h("input", { type: "checkbox", checked: true }) as HTMLInputElement;
  const err = h("p", { class: "warn small", role: "alert" });
  const btn = h("button", { class: "primary" }, "Open") as HTMLButtonElement;
  const go_ = async () => {
    if (btn.disabled) return;
    if (!inp.value) { err.textContent = "Type your phone passphrase"; return; }
    btn.disabled = true; btn.textContent = "Opening…"; err.textContent = "";
    try {
      const hd = peek(file);
      const k = await derive(inp.value, hd.salt, hd.iterations);
      await show(file, k);
      await store.putFile(file);
      await store.clearPending();
      if (remember.checked) await store.putKey(k); else await store.forgetKey();
    } catch (e) {
      err.textContent = (e as Error).message === "wrong passphrase" ? "That passphrase doesn't open it" : (e as Error).message;
      btn.disabled = false; btn.textContent = "Open";
    }
  };
  btn.addEventListener("click", go_);
  inp.addEventListener("input", () => { err.textContent = ""; });
  inp.addEventListener("keydown", (e) => e.key === "Enter" && go_());
  app.replaceChildren(h("div", { class: "lock" },
    h("img", { src: "./logo.png", alt: "" }), h("h1", {}, "LifeThrift"),
    changed ? h("p", { class: "muted center" }, "This summary has a new passphrase. Type the one you set on your PC.") : null,
    inp, err,
    h("label", { class: "check" }, remember, h("span", {}, "Remember on this phone")),
    btn,
    h("button", { class: "link", onclick: pickFile }, "Open a different file"),
    changed ? h("button", { class: "link", onclick: async () => { await store.clearPending(); start(); } }, "Show the older one") : null,
    h("p", { class: "hint center" }, icon("shield", 14), " Opened on this phone only")));
  setTimeout(() => inp.focus(), 50);
}

async function start() {
  const pending = await store.getPending();
  if (pending) return lockScreen(pending, true);
  const file = await store.getFile();
  if (!file) return welcome();
  const k = await store.getKey();
  if (k) {
    try { return await show(file, k); } catch { /* passphrase changed on the PC */ }
  }
  lockScreen(file);
}

// Opens without a connection once it has been opened once (not in dev, where files change).
if ("serviceWorker" in navigator && import.meta.env.PROD) navigator.serviceWorker.register("./sw.js").catch(() => {});
// Follow the phone's light/dark setting until the person picks one here.
let saved: string | null = null;
try { saved = localStorage.getItem("theme"); } catch { /* private mode */ }
document.documentElement.dataset.theme = saved ?? (matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light");
start();
