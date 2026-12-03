import { createElement, AlertTriangle, ArrowUpRight, Bell, Calendar, Camera, ChartNoAxesColumn, Check, CheckCircle, ChevronDown, ChevronLeft, ChevronRight, Circle, CircleHelp, Clock, Cloud, Copy, Folder, FolderOpen, House, Info, Landmark, Lock, Monitor, Moon, PiggyBank, Plus, Receipt, RefreshCw, Repeat, Settings, Shield, Smartphone, Star, Trash2, X } from "lucide";

// Only the icons the phone uses, so the download stays small.
const icons: Record<string, any> = { AlertTriangle, ArrowUpRight, Bell, Calendar, Camera, ChartNoAxesColumn, Check, CheckCircle, ChevronDown, ChevronLeft, ChevronRight, Circle, CircleHelp, Clock, Cloud, Copy, Folder, FolderOpen, House, Info, Landmark, Lock, Monitor, Moon, PiggyBank, Plus, Receipt, RefreshCw, Repeat, Settings, Shield, Smartphone, Star, Trash2, X };
import type { Money } from "./snapshot";

type Kid = Node | string | null | false | undefined;
export function h<K extends keyof HTMLElementTagNameMap>(tag: K, attrs: Record<string, any> = {}, ...kids: Kid[]): HTMLElementTagNameMap[K] {
  const el = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs)) {
    if (v == null || v === false) continue;
    if (k.startsWith("on") && typeof v === "function") el.addEventListener(k.slice(2), v);
    else if (k === "class") el.className = v;
    else el.setAttribute(k, String(v));
  }
  for (const c of kids) if (c != null && c !== false) el.append(c);
  return el;
}

const toPascal = (s: string) => s.replace(/(^|-)(\w)/g, (_, __, c) => c.toUpperCase());
export function icon(name: string, size = 20): SVGElement {
  const node = icons[toPascal(name)] ?? icons.Circle;
  const el = createElement(node) as unknown as SVGElement;
  el.setAttribute("width", String(size));
  el.setAttribute("height", String(size));
  el.setAttribute("aria-hidden", "true");
  return el;
}

// Minor-unit digits, same list as the PC (core/src/money.rs).
const EXP: Record<string, number> = { JPY: 0, KRW: 0, VND: 0, CLP: 0, ISK: 0, XOF: 0, XAF: 0, BHD: 3, KWD: 3, OMR: 3, JOD: 3, TND: 3, IQD: 3, LYD: 3 };
export function money(m: Money, whole = false): string {
  const e = EXP[m.currency] ?? 2;
  const d = whole ? 0 : e;
  try {
    return new Intl.NumberFormat("en-CA", { style: "currency", currency: m.currency, maximumFractionDigits: d, minimumFractionDigits: d }).format(m.minor / 10 ** e);
  } catch {
    return `${m.currency} ${(m.minor / 10 ** e).toFixed(d)}`;
  }
}
export const signed = (m: Money) => `${m.minor >= 0 ? "+" : "−"}${money({ ...m, minor: Math.abs(m.minor) }, true)}`;

/** A thin bar with its number: numbers are shown as small visuals, not bare figures. */
export function bar(pct: number, cls = ""): HTMLElement {
  return h("div", { class: `bar ${cls}` }, h("i", { style: `width:${Math.max(2, Math.min(100, pct))}%` }));
}
