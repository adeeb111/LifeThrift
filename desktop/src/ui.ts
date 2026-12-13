// Small DOM helpers: no framework, no virtual DOM. Each page renders into its own node.
import { createElement, type IconNode } from "lucide";
import * as I from "lucide";

export type Money = { minor: number; currency: string };

export function h<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  attrs: Record<string, any> = {},
  ...kids: (Node | string | null | undefined | false)[]
): HTMLElementTagNameMap[K] {
  const e = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs)) {
    if (v === undefined || v === null || v === false) continue;
    if (k.startsWith("on") && typeof v === "function") e.addEventListener(k.slice(2), v);
    else if (k === "class") e.className = v;
    else if (k === "style") e.setAttribute("style", v);
    else if (k in e && typeof v !== "string") (e as any)[k] = v;
    else e.setAttribute(k, v === true ? "" : String(v));
  }
  for (const c of kids) if (c !== null && c !== undefined && c !== false) e.append(c);
  // Clickable rows ("click" class) work from the keyboard too: Tab reaches them, Enter or Space opens them.
  if (typeof attrs.onclick === "function" && /(^|\s)click(\s|$)/.test(attrs.class ?? "") && !["BUTTON", "A", "INPUT", "SELECT", "TEXTAREA"].includes(e.tagName)) {
    if (!e.hasAttribute("tabindex")) e.setAttribute("tabindex", "0");
    if (!e.hasAttribute("role")) e.setAttribute("role", "button");
    e.addEventListener("keydown", (ev) => {
      const k = (ev as KeyboardEvent).key;
      if ((k === "Enter" || k === " ") && ev.target === e) { ev.preventDefault(); e.click(); }
    });
  }
  return e;
}

const ICONS: Record<string, IconNode> = {
  home: I.House, wallet: I.Wallet, scan: I.ScanLine, "trending-up": I.TrendingUp, house: I.Warehouse,
  radar: I.Radar, plan: I.Calculator, vault: I.Shield, bell: I.Bell, plus: I.Plus, upload: I.Upload,
  refresh: I.RefreshCw, lock: I.Lock, sun: I.Sun, moon: I.Moon, check: I.Check, x: I.X, trash: I.Trash2,
  chevron: I.ChevronRight, mail: I.Mail, user: I.User, help: I.HelpCircle, repeat: I.Repeat, eye: I.Eye, "eye-off": I.EyeOff, link: I.Link2, alert: I.TriangleAlert, calendar: I.CalendarClock, receipt: I.Receipt,
  bank: I.Landmark, chart: I.ChartColumn, list: I.List, star: I.Star, settings: I.Settings, key: I.KeyRound,
  download: I.Download, sync: I.ArrowLeftRight, car: I.Car, cart: I.ShoppingCart, file: I.FileText,
  search: I.Search, clock: I.Clock, folder: I.FolderOpen, inbox: I.Inbox, gift: I.PiggyBank, copy: I.Copy, tag: I.Tag, edit: I.Pencil, info: I.Info, arrowUp: I.ArrowUpRight, arrowDown: I.ArrowDownRight,
  piggy: I.PiggyBank, health: I.HeartPulse, shield: I.ShieldCheck, trendDown: I.TrendingDown, trendUp: I.TrendingUp, users: I.Users, globe: I.Globe, sliders: I.SlidersHorizontal, tax: I.Landmark, sunset: I.Sunset, heart: I.Heart, scale: I.Scale, phone: I.Smartphone, split: I.Split, message: I.MessageCircle,
};

export function icon(name: string): SVGElement {
  const node = ICONS[name] ?? I.Circle;
  const svg = createElement(node);
  svg.setAttribute("aria-hidden", "true");
  svg.classList.add("lucide");
  return svg;
}

const fmtCache: Record<string, Intl.NumberFormat> = {};
function fmt(cur: string, digits: number) {
  const k = cur + digits;
  return (fmtCache[k] ??= new Intl.NumberFormat("en-CA", { style: "currency", currency: cur, minimumFractionDigits: digits, maximumFractionDigits: digits }));
}
// Minor-unit digits: the same list as core/src/money.rs.
const EXP: Record<string, number> = { JPY: 0, KRW: 0, VND: 0, CLP: 0, ISK: 0, XOF: 0, XAF: 0, BHD: 3, KWD: 3, OMR: 3, JOD: 3, TND: 3, IQD: 3, LYD: 3 };
export const EXP_OF = (cur: string) => EXP[cur] ?? 2;

/** Display only. All math happens in Rust. */
export function money(m: Money | null | undefined, opts: { sign?: boolean; whole?: boolean } = {}): string {
  if (!m) return "—";
  const e = EXP[m.currency] ?? 2;
  const v = m.minor / 10 ** e;
  const s = fmt(m.currency, opts.whole ? 0 : e).format(Math.abs(v));
  return (v < 0 ? "−" : opts.sign && v > 0 ? "+" : "") + s;
}

export function amt(m: Money | null | undefined, sign = true): HTMLElement {
  const cls = !m ? "" : m.minor > 0 ? "in" : m.minor < 0 ? "out" : "";
  return h("span", { class: `amt ${cls}` }, money(m, { sign }));
}

/** Parse what a person types ("1,234.50") into minor units, or null.
 *  Commas count only as thousands separators ("12,50" is refused, not read as 1250). */
export function toMinor(text: string, currency = "CAD"): number | null {
  const raw = text.replace(/[\s$]/g, "");
  if (raw.includes(",") && !/^-?\d{1,3}(,\d{3})+(\.\d+)?$/.test(raw)) return null;
  const t = raw.replace(/,/g, "");
  if (!/^-?\d+(\.\d+)?$/.test(t)) return null;
  const e = EXP[currency] ?? 2;
  const [w, f = ""] = t.replace("-", "").split(".");
  if (f.length > e) return null;
  const n = Number(w) * 10 ** e + Number((f + "000").slice(0, e) || "0");
  return t.startsWith("-") ? -n : n;
}

export function bar(pct: number, over = false): HTMLElement {
  const p = Math.max(0, Math.min(100, pct));
  return h("div", { class: `bar${over ? " over" : ""}`, title: `${Math.round(pct)}%` }, h("i", { style: `width:${p}%` }));
}

/** Where a value sits in a low–high range, as a tick on a track. */
export function range(pct: number | null): HTMLElement {
  if (pct === null || pct === undefined) return h("span", { class: "muted small" }, "—");
  return h("div", { class: "range", title: `${pct}% of 52-week range` }, h("i", { style: `left:calc(${pct}% - 1px)` }));
}

export function spark(values: number[]): SVGElement {
  const ns = "http://www.w3.org/2000/svg";
  const svg = document.createElementNS(ns, "svg");
  svg.setAttribute("class", "spark");
  svg.setAttribute("viewBox", "0 0 84 24");
  if (values.length > 1) {
    const lo = Math.min(...values), hi = Math.max(...values), span = hi - lo || 1;
    const d = values.map((v, i) => `${i ? "L" : "M"}${(i / (values.length - 1)) * 82 + 1} ${22 - ((v - lo) / span) * 20}`).join(" ");
    const p = document.createElementNS(ns, "path");
    p.setAttribute("d", d);
    svg.append(p);
  }
  return svg;
}

export function pct(bp: number | null | undefined): HTMLElement {
  if (bp === null || bp === undefined) return h("span", { class: "muted" }, "—");
  const v = bp / 100;
  return h("span", { class: `amt ${v > 0 ? "in" : v < 0 ? "out" : ""}` }, `${v > 0 ? "+" : v < 0 ? "−" : ""}${Math.abs(v).toFixed(2)}%`);
}

export function card(title: string, ic: string, ...body: (Node | string | null | false)[]): HTMLElement {
  return h("section", { class: "card" }, h("h2", {}, icon(ic), title), ...body);
}

export function empty(text: string): HTMLElement {
  return h("div", { class: "empty" }, text);
}

export function busy(): HTMLElement {
  return h("div", { class: "busy" }, icon("clock"), "Working…");
}

let toastTimer = 0;
export function toast(text: string, err = false, action?: { label: string; icon?: string; run: () => void }) {
  // Errors come from Rust and from pages; start every one with a capital, so they read the same.
  if (err) text = text.charAt(0).toUpperCase() + text.slice(1);
  document.querySelector(".toast")?.remove();
  const t = h("div", { class: `toast${err ? " err" : ""}`, role: "status" }, text,
    action ? h("button", { class: "btn", onclick: () => { t.remove(); action.run(); } }, action.icon ? icon(action.icon) : null, action.label) : null);
  document.body.append(t);
  clearTimeout(toastTimer);
  toastTimer = window.setTimeout(() => t.remove(), action ? 15000 : err ? 6000 : 3000);
}

export function modal(title: string, body: Node, actions: { label: string; primary?: boolean; run: () => Promise<boolean | void> | boolean | void }[], opts: { sticky?: boolean; closeLabel?: string } = {}): Promise<void> {
  return new Promise((done) => {
    const opener = document.activeElement as HTMLElement | null;
    const close = () => { back.remove(); document.removeEventListener("keydown", esc); opener?.focus?.(); done(); };
    // Only the top dialog answers keys. Escape closes it (sticky ones, like the one-time
    // recovery secret, close only through their own button); Tab stays inside it.
    const esc = (e: KeyboardEvent) => {
      const all = document.querySelectorAll(".modal-back");
      if (all[all.length - 1] !== back) return;
      if (e.key === "Escape" && !opts.sticky) { e.stopPropagation(); close(); }
      if (e.key === "Tab") {
        const f = [...back.querySelectorAll<HTMLElement>("button,input,select,textarea,[tabindex]:not([tabindex='-1'])")].filter((x) => !(x as HTMLButtonElement).disabled && x.offsetParent !== null);
        if (!f.length) return;
        const first = f[0], last = f[f.length - 1];
        if (e.shiftKey && document.activeElement === first) { e.preventDefault(); last.focus(); }
        else if (!e.shiftKey && document.activeElement === last) { e.preventDefault(); first.focus(); }
        else if (!back.contains(document.activeElement)) { e.preventDefault(); first.focus(); }
      }
    };
    document.addEventListener("keydown", esc);
    const buttons = actions.map((a) =>
      h("button", {
        class: `btn${a.primary ? " primary" : ""}`,
        onclick: async () => { try { if ((await a.run()) !== false) close(); } catch (e) { toast(String(e), true); } },
      }, a.label),
    );
    const back = h("div", { class: "modal-back", onclick: (e: Event) => e.target === back && !opts.sticky && close() },
      h("div", { class: "modal", role: "dialog", "aria-modal": "true", "aria-label": title }, h("h3", {}, title), body,
        h("div", { class: "actions" }, opts.sticky ? null : h("button", { class: "btn ghost", onclick: close }, opts.closeLabel ?? "Cancel"), ...buttons)));
    document.body.append(back);
    (back.querySelector("input,select,textarea,button.primary") as HTMLElement | null)?.focus();
  });
}

export function field(label: string, input: HTMLElement): HTMLElement {
  return h("label", { class: "f" }, label, input);
}

export function tabs(names: [string, string, string][], current: string, pick: (k: string) => void): HTMLElement {
  return h("div", { class: "tabs", role: "tablist" }, ...names.map(([k, label, ic]) => h("button", { class: k === current ? "on" : "", role: "tab", "aria-selected": k === current ? "true" : "false", onclick: () => pick(k) }, icon(ic), label)));
}

export function isoToday(): string {
  const d = new Date();
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
}

export function shortDate(iso: string): string {
  const d = new Date(iso.length === 10 ? iso + "T12:00:00" : iso);
  return isNaN(+d) ? iso : d.toLocaleDateString("en-CA", { month: "short", day: "numeric" });
}

export function uuid(): string {
  return crypto.randomUUID();
}
