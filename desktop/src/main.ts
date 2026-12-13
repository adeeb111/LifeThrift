// App shell: lock screen, sidebar, page switching. Each page lives in pages/ and
// only re-renders itself (no full-window redraws).
import { listen } from "@tauri-apps/api/event";
import { call } from "./api";
import { h, icon, modal, field, toast } from "./ui";
import overview from "./pages/overview";
import capture from "./pages/capture";
import money from "./pages/money";
import spending from "./pages/spending";
import groceries from "./pages/groceries";
import invest from "./pages/invest";
import household from "./pages/household";
import radar from "./pages/radar";
import plan from "./pages/plan";
import tax from "./pages/tax";
import inputs from "./pages/inputs";
import home from "./pages/home";
import vault from "./pages/vault";
import invoices from "./pages/invoices";
import desk, { flushNote } from "./pages/desk";
import ask, { flushAsk, askTheme, wipeAskTraces } from "./pages/ask";
import { startIntake } from "./intake";

export type Page = { key: string; label: string; icon: string; group: Group; module?: string; render: (root: HTMLElement) => Promise<void> };
type Group = "Today" | "Money" | "Future" | "Setup";

// Four groups, short labels. Pages with no data yet stay out of the way until they do.
const PAGES: Page[] = [
  { key: "overview", label: "Overview", icon: "home", group: "Today", render: overview },
  { key: "ask", label: "Ask", icon: "message", group: "Today", module: "ask", render: ask },
  { key: "capture", label: "Add files", icon: "scan", group: "Today", module: "capture", render: capture },
  { key: "desk", label: "Notes & tasks", icon: "list", group: "Today", module: "desk", render: desk },
  { key: "spending", label: "Spending", icon: "chart", group: "Money", module: "money", render: spending },
  { key: "money", label: "Accounts & bills", icon: "wallet", group: "Money", module: "money", render: money },
  { key: "groceries", label: "Groceries", icon: "cart", group: "Money", module: "household", render: groceries },
  { key: "home", label: "Sent home", icon: "heart", group: "Money", module: "money", render: home },
  { key: "invoices", label: "Invoices", icon: "file", group: "Money", module: "invoice", render: invoices },
  { key: "invest", label: "Investments", icon: "trending-up", group: "Future", module: "invest", render: invest },
  { key: "tax", label: "Tax", icon: "tax", group: "Future", module: "tax", render: tax },
  { key: "plan", label: "Retirement", icon: "plan", group: "Future", render: plan },
  { key: "inputs", label: "My numbers", icon: "sliders", group: "Setup", render: inputs },
  { key: "household", label: "Home items", icon: "house", group: "Setup", module: "household", render: household },
  { key: "radar", label: "Alerts", icon: "radar", group: "Setup", module: "radar", render: radar },
  { key: "vault", label: "Vault", icon: "vault", group: "Setup", render: vault },
];
const GROUPS: Group[] = ["Today", "Money", "Future", "Setup"];

const app = document.getElementById("app")!;
let current = "overview";
let mainEl: HTMLElement;
let askEl: HTMLElement;
let enabled = new Set<string>();
let hasData: Record<string, boolean> = {};
let showAll = (() => { try { return localStorage.getItem("nav_all") === "1"; } catch { return false; } })();

function theme(next?: string) {
  const t = next ?? localStorage.getItem("theme") ?? (matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light");
  document.documentElement.dataset.theme = t;
  askTheme(t);
  try { localStorage.setItem("theme", t); } catch {}
  return t;
}

export function go(key: string) {
  // Leaving Ask: what it learned is saved before its frame goes (the save runs here, not in the frame).
  if (current === "ask") void flushAsk();
  current = key;
  document.querySelectorAll("nav.side a").forEach((a) => a.classList.toggle("on", (a as HTMLElement).dataset.k === key));
  const page = PAGES.find((p) => p.key === key)!;
  // Ask keeps its chat only in memory (nothing on disk), so its frame stays alive while other pages show, and goes
  // at lock with the rest of the screen.
  mainEl.hidden = key === "ask";
  askEl.hidden = key !== "ask";
  if (key === "ask") {
    if (!askEl.firstChild) page.render(askEl).then(() => refreshNav()).catch((e) => askEl.append(h("div", { class: "note warn" }, icon("alert"), String(e))));
    return;
  }
  // Each visit gets its own box. If you switch pages before a slow one finishes,
  // its late results land in a box that's no longer on screen.
  const root = h("div", { class: "page-root" });
  mainEl.replaceChildren(root);
  page.render(root).then(() => refreshNav()).catch((e) => {
    if (String(e).includes("locked")) return showLock();
    root.append(h("div", { class: "note warn" }, icon("alert"), String(e)));
  });
}

export async function refreshNav() {
  const [f, d] = await Promise.all([call<{ key: string; enabled: boolean }[]>("features"), call<Record<string, boolean>>("nav_state").catch(() => ({}))]);
  enabled = new Set(f.filter((x) => x.enabled).map((x) => x.key));
  hasData = d;
  let hidden = 0;
  document.querySelectorAll<HTMLElement>("nav.side a[data-k]").forEach((a) => {
    const k = a.dataset.k!, m = a.dataset.m;
    const on = !m || enabled.has(m);
    const empty = k in hasData && !hasData[k] && k !== current;
    if (on && empty) hidden++;
    a.style.display = on && (showAll || !empty) ? "" : "none";
  });
  // A heading with nothing under it goes too.
  document.querySelectorAll<HTMLElement>("nav.side .grp").forEach((g) => {
    const links = [...document.querySelectorAll<HTMLElement>(`nav.side a[data-g="${g.dataset.g}"]`)];
    g.style.display = links.some((a) => a.style.display !== "none") ? "" : "none";
  });
  const more = document.querySelector<HTMLElement>("nav.side .more");
  if (more) {
    more.style.display = hidden ? "" : "none";
    more.replaceChildren(icon(showAll ? "eye-off" : "eye"), showAll ? "Hide empty" : `Show all (${hidden} empty)`);
  }
  const alerts: any[] = enabled.has("radar") ? await call("alerts", { unseen: true }) : [];
  const badge = document.querySelector("nav.side a[data-k=radar] .badge");
  if (badge) badge.textContent = alerts.length ? String(alerts.length) : "";
  (badge as HTMLElement | null)?.style.setProperty("display", alerts.length ? "" : "none");
}

async function shell() {
  app.className = "";
  const nav = h("nav", { class: "side", "aria-label": "Sections" },
    h("div", { class: "brand" }, h("img", { src: "/logo.png", alt: "" }), "LifeThrift"),
    ...GROUPS.flatMap((g) => [
      h("div", { class: "grp", "data-g": g }, g),
      ...PAGES.filter((p) => p.group === g).map((p) =>
        h("a", { "data-k": p.key, "data-m": p.module, "data-g": g, tabindex: "0", onclick: () => go(p.key), onkeydown: (e: KeyboardEvent) => (e.key === "Enter" || e.key === " ") && (e.preventDefault(), go(p.key)) },
          icon(p.icon), p.label, p.key === "radar" ? h("span", { class: "badge", style: "display:none" }) : null)),
    ]),
    h("a", { class: "more", tabindex: "0", style: "display:none", onkeydown: (e: KeyboardEvent) => (e.key === "Enter" || e.key === " ") && (e.target as HTMLElement).click(), onclick: () => {
      showAll = !showAll;
      try { localStorage.setItem("nav_all", showAll ? "1" : "0"); } catch {}
      refreshNav().catch(() => {});
    } }),
    h("div", { class: "grow" }),
    h("div", { class: "foot" },
      h("button", { class: "btn icon ghost", title: "Light / dark", "aria-label": "Light or dark", onclick: () => theme(document.documentElement.dataset.theme === "dark" ? "light" : "dark") }, icon("moon")),
      h("button", { class: "btn icon ghost", title: "Lock", "aria-label": "Lock", onclick: async () => { await flushNote?.(); await flushAsk(); await call("lock"); lockedByHand = true; showLock(); } }, icon("lock"))),
  );
  mainEl = h("main", {});
  askEl = h("main", { class: "ask-main", hidden: true });
  app.replaceChildren(nav, mainEl, askEl);
  await refreshNav();
  go(current);
}

let lockedByHand = false;

/** A passphrase field with its own show / hide eye, always visible. */
function secret(input: HTMLInputElement): HTMLElement {
  const eye: HTMLButtonElement = h("button", { type: "button", class: "btn icon ghost", title: "Show", "aria-label": "Show passphrase", onclick: () => {
    const show = input.type === "password";
    input.type = show ? "text" : "password";
    eye.replaceChildren(icon(show ? "eye-off" : "eye"));
    eye.title = show ? "Hide" : "Show";
  } }, icon("eye"));
  return h("div", { class: "pw" }, input, eye);
}

/** Runs a button's work once: the button is off and says what is happening until it ends (a second click does
 *  nothing; never looks hung). */
async function pressed(btn: HTMLButtonElement, doing: string, run: () => Promise<void>) {
  if (btn.disabled) return;
  const was = [...btn.childNodes];
  btn.disabled = true;
  btn.replaceChildren(icon("clock"), doing);
  try { await run(); } finally { btn.disabled = false; btn.replaceChildren(...was); }
}

async function showLock() {
  app.className = "locked";
  wipeAskTraces();
  const st = await call<{ has_vault: boolean; remembered: boolean }>("status");
  const box = h("div", { class: "lock" }, h("img", { src: "/logo.png", alt: "" }));
  app.replaceChildren(box);
  if (st.remembered && !lockedByHand) {
    try { await call("unlock", {}); return shell(); } catch {}
  }
  if (!st.has_vault) {
    const pass = h("input", { type: "password", autocomplete: "new-password", placeholder: "At least 10 characters" });
    const again = h("input", { type: "password", autocomplete: "new-password" });
    const name = h("input", { value: "My PC" });
    box.append(
      h("h1", {}, "Your money, on your PC"),
      h("p", { class: "muted" }, "No account. Nothing leaves this computer unless you choose."),
      field("Passphrase", secret(pass)), field("Again", secret(again)), field("This device", name),
      h("button", { class: "btn primary", onclick: (e: MouseEvent) => pressed(e.currentTarget as HTMLButtonElement, "Making your vault…", async () => {
        if (pass.value !== again.value) return toast("Passphrases don't match.", true);
        let r: { recovery: string };
        try { r = await call<{ recovery: string }>("create", { passphrase: pass.value, device_name: name.value }); } catch (e) { return toast(String(e), true); }
        await modal("Your recovery secret", h("div", {},
          h("p", {}, "Write this down. It's the only way back in if you forget your passphrase. There is no reset."),
          h("div", { class: "secret" }, r.recovery)), [{ label: "I wrote it down", primary: true, run: () => {} }], { sticky: true });
        shell();
      }) }, icon("check"), "Create vault"),
      h("button", { class: "btn ghost", onclick: restoreDialog }, icon("download"), "Restore a backup"),
    );
    return;
  }
  const pass = h("input", { type: "password", autocomplete: "current-password", placeholder: "Passphrase" });
  const go1: HTMLButtonElement = h("button", { class: "btn primary", onclick: () => unlock() }, icon("lock"), "Unlock");
  const unlock = () => pressed(go1, "Unlocking…", async () => {
    try { await call("unlock", { passphrase: pass.value }); } catch (e) { toast(String(e), true); pass.select(); return; }
    shell();
  });
  pass.addEventListener("keydown", (e) => e.key === "Enter" && unlock());
  box.append(h("h1", {}, "Welcome back"), secret(pass), go1,
    h("button", { class: "btn ghost", onclick: recoverDialog }, icon("key"), "Use recovery secret"));
  pass.focus();
}

function recoverDialog() {
  const sec = h("input", { placeholder: "XXXX-XXXX-…" });
  modal("Unlock with recovery secret", field("Recovery secret", sec), [{ label: "Unlock", primary: true, run: async () => {
    await call("unlock", { recovery: sec.value });
    await shell();
    // The passphrase was forgotten: set a new one now, so the secret isn't needed every start.
    const { changePass } = await import("./pages/vault");
    await changePass(sec.value);
  } }]);
}

async function restoreDialog() {
  const { pickFile } = await import("./api");
  const path = await pickFile("LifeThrift backup", ["ltbackup"]);
  if (!path) return;
  const sec = h("input", { placeholder: "Recovery secret or passphrase", type: "password" });
  modal("Restore backup", field("Secret", sec), [{ label: "Restore", primary: true, run: async () => { await call("restore", { path, secret: sec.value, replace: true }); toast("Restored. From now on use the passphrase you had when this backup was made."); shell(); } }]);
}

theme();
startIntake(() => !app.classList.contains("locked") && !!mainEl);
listen("alerts", () => refreshNav().catch(() => {}));
listen("quotes", () => {
  // Fresh prices redraw the page, but never while you're typing in it.
  // Nor under an open dialog, nor while a section is opened up (its edits would be lost).
  const typing = mainEl?.contains(document.activeElement) && ["INPUT", "SELECT", "TEXTAREA"].includes(document.activeElement!.tagName);
  const busy = !!document.querySelector(".modal-back") || !!mainEl?.querySelector("details[open]");
  if ((current === "invest" || current === "overview") && !typing && !busy) go(current);
});
// Any action that fails without its own message still tells you.
window.addEventListener("unhandledrejection", (e) => { const m = String((e as PromiseRejectionEvent).reason ?? ""); if (m && !m.includes("locked")) toast(m, true); });
showLock();
