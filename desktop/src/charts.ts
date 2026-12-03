// Flat 2D vector charts. One accent colour in shades + neutral greys; red only for "over".
// Pure SVG, no library, no animation.

const NS = "http://www.w3.org/2000/svg";

function el(tag: string, attrs: Record<string, string | number> = {}, ...kids: (SVGElement | string)[]): SVGElement {
  const e = document.createElementNS(NS, tag);
  for (const [k, v] of Object.entries(attrs)) e.setAttribute(k, String(v));
  for (const k of kids) e.append(typeof k === "string" ? document.createTextNode(k) : k);
  return e;
}

function svg(w: number, h: number, label: string): SVGSVGElement {
  const s = el("svg", { viewBox: `0 0 ${w} ${h}`, role: "img", "aria-label": label, class: "chart" }) as SVGSVGElement;
  return s;
}

export const short = (minor: number) => {
  const v = Math.abs(minor) / 100;
  const t = v >= 1e6 ? `${(v / 1e6).toFixed(1)}M` : v >= 1e4 ? `${Math.round(v / 1e3)}k` : v >= 1e3 ? `${(v / 1e3).toFixed(1)}k` : `${Math.round(v)}`;
  return `${minor < 0 ? "−" : ""}$${t}`;
};

/** Shade n of k: darker = bigger. */
export function shade(i: number, k: number): number {
  return k <= 1 ? 1 : 1 - (i / (k - 1)) * 0.75;
}

/** Month pace: income (thin grey step), actual spend (solid), projection (dashed), break-even gap shaded. */
export function paceChart(points: { day: number; spent: number | null; projected: number | null; income: number }[], over: boolean): SVGSVGElement {
  const W = 640, H = 200, L = 44, R = 12, T = 12, B = 24;
  const s = svg(W, H, "Spending pace this month");
  const max = Math.max(1, ...points.map((p) => Math.max(p.spent ?? 0, p.projected ?? 0, p.income)));
  const n = points.length;
  const x = (d: number) => L + ((d - 1) / Math.max(1, n - 1)) * (W - L - R);
  const y = (v: number) => T + (1 - v / max) * (H - T - B);
  for (const f of [0, 0.5, 1]) {
    s.append(el("line", { x1: L, x2: W - R, y1: y(max * f), y2: y(max * f), class: "grid" }));
    s.append(el("text", { x: L - 6, y: y(max * f) + 4, "text-anchor": "end", class: "axis" }, short(max * f)));
  }
  for (const d of [1, Math.ceil(n / 2), n]) s.append(el("text", { x: x(d), y: H - 6, "text-anchor": "middle", class: "axis" }, String(d)));
  const path = (pts: [number, number][]) => pts.map(([a, b], i) => `${i ? "L" : "M"}${a.toFixed(1)} ${b.toFixed(1)}`).join(" ");
  // income as a step line
  const inc: [number, number][] = [];
  points.forEach((p, i) => { if (i) inc.push([x(p.day), y(points[i - 1].income)]); inc.push([x(p.day), y(p.income)]); });
  s.append(el("path", { d: path(inc), class: "line-income" }));
  const act = points.filter((p) => p.spent !== null).map((p) => [x(p.day), y(p.spent!)] as [number, number]);
  if (act.length) {
    const area = path(act) + ` L${act[act.length - 1][0]} ${y(0)} L${act[0][0]} ${y(0)} Z`;
    s.append(el("path", { d: area, class: "area-spend" }));
    s.append(el("path", { d: path(act), class: "line-spend" }));
  }
  const proj = points.filter((p) => p.projected !== null).map((p) => [x(p.day), y(p.projected!)] as [number, number]);
  if (proj.length > 1) s.append(el("path", { d: path(proj), class: `line-proj${over ? " over" : ""}` }));
  const today = act[act.length - 1];
  if (today) s.append(el("circle", { cx: today[0], cy: today[1], r: 4, class: "dot" }));
  return s;
}

/** Vertical bars by month, with income as a short tick on each. */
export function monthBars(data: { label: string; value: number; mark?: number }[], W = 640, H = 170): SVGSVGElement {
  const L = 8, B = 22, T = 10;
  const s = svg(W, H, "Spending by month");
  const max = Math.max(1, ...data.map((d) => Math.max(d.value, d.mark ?? 0)));
  const bw = (W - L * 2) / data.length;
  data.forEach((d, i) => {
    const h = (d.value / max) * (H - B - T);
    const x0 = L + i * bw + bw * 0.18, w = bw * 0.64;
    const last = i === data.length - 1;
    s.append(el("rect", { x: x0, y: H - B - h, width: w, height: Math.max(1, h), rx: 3, class: last ? "mbar-now" : "mbar" }));
    if (d.mark) {
      const my = H - B - (d.mark / max) * (H - B - T);
      s.append(el("line", { x1: x0 - 3, x2: x0 + w + 3, y1: my, y2: my, class: "mark" }));
    }
    s.append(el("text", { x: x0 + w / 2, y: H - 6, "text-anchor": "middle", class: "axis" }, d.label));
  });
  return s;
}

/** Donut of shares. Segments use shades of the accent. */
export function donut(parts: { label: string; value: number }[], centre: string, sub: string): SVGSVGElement {
  const S = 180, r = 70, w = 22;
  const s = svg(S, S, "Share by group");
  const total = parts.reduce((a, p) => a + p.value, 0) || 1;
  let a0 = -Math.PI / 2;
  parts.forEach((p, i) => {
    const a1 = a0 + (p.value / total) * Math.PI * 2;
    const large = a1 - a0 > Math.PI ? 1 : 0;
    const pt = (a: number, rr: number) => `${S / 2 + rr * Math.cos(a)} ${S / 2 + rr * Math.sin(a)}`;
    const d = `M${pt(a0, r)} A${r} ${r} 0 ${large} 1 ${pt(a1 - 0.0001, r)}`;
    const seg = el("path", { d, class: "seg", "stroke-width": w, "stroke-opacity": shade(i, parts.length).toFixed(2) });
    seg.append(el("title", {}, `${p.label}: ${Math.round((p.value / total) * 100)}%`));
    s.append(seg);
    a0 = a1;
  });
  s.append(el("text", { x: S / 2, y: S / 2 + 2, "text-anchor": "middle", class: "centre" }, centre));
  s.append(el("text", { x: S / 2, y: S / 2 + 20, "text-anchor": "middle", class: "axis" }, sub));
  return s;
}

/** Ring showing a percentage (savings rate). */
export function ring(pct: number, label: string, over = false): SVGSVGElement {
  const S = 92, r = 36;
  const s = svg(S, S, label);
  s.style.width = `${S}px`;
  s.style.flex = "none";
  const c = 2 * Math.PI * r;
  const p = Math.max(0, Math.min(100, Math.abs(pct)));
  s.append(el("circle", { cx: S / 2, cy: S / 2, r, class: "ring-bg" }));
  s.append(el("circle", { cx: S / 2, cy: S / 2, r, class: `ring${over ? " over" : ""}`, "stroke-dasharray": `${(p / 100) * c} ${c}`, transform: `rotate(-90 ${S / 2} ${S / 2})` }));
  s.append(el("text", { x: S / 2, y: S / 2 + 6, "text-anchor": "middle", class: "centre small" }, `${pct}%`));
  return s;
}

/** Treemap (slice-and-dice, alternating) for items; shade by group. */
export function treemap(items: { label: string; value: number; group: number; groups: number; sub: string }[]): SVGSVGElement {
  const W = 640, H = 260;
  const s = svg(W, H, "What you spend on");
  const total = items.reduce((a, b) => a + b.value, 0) || 1;
  const place = (list: typeof items, x: number, y: number, w: number, h: number, vertical: boolean) => {
    if (!list.length) return;
    if (list.length === 1) return cell(list[0], x, y, w, h);
    const sum = list.reduce((a, b) => a + b.value, 0);
    let acc = 0, k = 0;
    while (k < list.length - 1 && acc + list[k].value <= sum / 2) acc += list[k++].value;
    if (k === 0) { acc = list[0].value; k = 1; }
    const f = acc / sum;
    if (vertical) {
      place(list.slice(0, k), x, y, w * f, h, !vertical);
      place(list.slice(k), x + w * f, y, w * (1 - f), h, !vertical);
    } else {
      place(list.slice(0, k), x, y, w, h * f, !vertical);
      place(list.slice(k), x, y + h * f, w, h * (1 - f), !vertical);
    }
  };
  const cell = (it: (typeof items)[number], x: number, y: number, w: number, h: number) => {
    const g = el("g", {});
    g.append(el("rect", { x: x + 1, y: y + 1, width: Math.max(0, w - 2), height: Math.max(0, h - 2), rx: 4, class: "tile", "fill-opacity": (0.25 + 0.75 * shade(it.group, it.groups)).toFixed(2) }));
    g.append(el("title", {}, `${it.label} · ${it.sub} · ${Math.round((it.value / total) * 100)}%`));
    if (w > 70 && h > 34) {
      g.append(el("text", { x: x + 8, y: y + 18, class: "tile-label" }, it.label.length * 7 > w - 12 ? it.label.slice(0, Math.max(3, Math.floor((w - 16) / 7))) + "…" : it.label));
      g.append(el("text", { x: x + 8, y: y + 33, class: "tile-sub" }, it.sub));
    }
    s.append(g);
  };
  place([...items].sort((a, b) => b.value - a.value), 0, 0, W, H, true);
  return s;
}

/** Seven cells Mon..Sun; darker = more spending. */
export function weekStrip(values: number[]): SVGSVGElement {
  const W = 640, H = 64;
  const s = svg(W, H, "Spending by weekday");
  const max = Math.max(1, ...values);
  const names = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
  const cw = W / 7;
  values.forEach((v, i) => {
    s.append(el("rect", { x: i * cw + 3, y: 2, width: cw - 6, height: 36, rx: 6, class: "tile", "fill-opacity": (0.12 + 0.88 * (v / max)).toFixed(2) }));
    s.append(el("text", { x: i * cw + cw / 2, y: 25, "text-anchor": "middle", class: v / max > 0.55 ? "tile-label" : "axis" }, short(v)));
    s.append(el("text", { x: i * cw + cw / 2, y: 58, "text-anchor": "middle", class: "axis" }, names[i]));
  });
  return s;
}

/** Round initial badge for a company (no logos fetched; stays offline). */
export function badge(name: string): HTMLElement {
  const b = document.createElement("span");
  b.className = "mbadge";
  b.textContent = name.replace(/[^A-Za-z0-9]/g, "").slice(0, 2).toUpperCase() || "?";
  return b;
}

/** "Where your tax comes from": one row per step, bars on a shared scale.
 *  kind: base (grey), minus (accent outline), result (accent), good (accent, refund), bad (warn, owing). */
export function steps(rows: { label: string; value: number; kind: "base" | "minus" | "result" | "good" | "bad"; note?: string }[]): SVGSVGElement {
  const W = 640, RH = 30, L = 170, R = 90;
  const H = rows.length * RH + 8;
  const s = svg(W, H, "How your tax is worked out");
  s.style.maxWidth = "760px";
  const max = Math.max(1, ...rows.map((r) => Math.abs(r.value)));
  rows.forEach((r, i) => {
    const y = 4 + i * RH;
    const w = Math.max(2, (Math.abs(r.value) / max) * (W - L - R));
    s.append(el("text", { x: 0, y: y + 19, class: "axis lbl" }, r.label));
    s.append(el("rect", { x: L, y: y + 6, width: w, height: 18, rx: 3, class: `st st-${r.kind}` }));
    s.append(el("text", { x: L + w + 6, y: y + 19, class: "axis val" }, `${r.kind === "minus" ? "−" : ""}${short(Math.abs(r.value))}`));
    if (r.note) s.lastChild!.appendChild(el("title", {}, r.note));
  });
  return s;
}

/** Tax brackets as steps: each slice of income has its own rate (height).
 *  Slices you've filled are solid; the marker is your taxable income. */
export function buckets(brackets: [number | null, number][], income: number): SVGSVGElement {
  const W = 640, H = 190, B = 34, T = 22;
  const s = svg(W, H, "Tax brackets");
  s.style.maxWidth = "860px";
  const top = Math.max(income * 1.25, (brackets[brackets.length - 2]?.[0] ?? income) * 1.05);
  const maxRate = Math.max(...brackets.map((b) => b[1]));
  const x = (v: number) => (Math.min(v, top) / top) * W;
  let lo = 0;
  brackets.forEach(([hiRaw, bp], i) => {
    const hi = hiRaw ?? top;
    if (lo >= top) return;
    const h = (bp / maxRate) * (H - B - T);
    const x0 = x(lo), x1 = x(hi);
    s.append(el("rect", { x: x0 + 1, y: H - B - h, width: Math.max(1, x1 - x0 - 2), height: h, rx: 2, class: "bk" }));
    const filled = Math.min(Math.max(income - lo, 0), hi - lo);
    if (filled > 0) s.append(el("rect", { x: x0 + 1, y: H - B - h, width: Math.max(1, x(lo + filled) - x0 - 2), height: h, rx: 2, class: "bk-on", "fill-opacity": (0.45 + (0.55 * i) / brackets.length).toFixed(2) }));
    if (x1 - x0 > 34) s.append(el("text", { x: (x0 + x1) / 2, y: H - B - h - 6, "text-anchor": "middle", class: "axis" }, `${(bp / 100).toFixed(bp % 100 ? 1 : 0)}%`));
    if (hiRaw && hi < top) s.append(el("text", { x: x1, y: H - B + 14, "text-anchor": "middle", class: "axis" }, short(hi)));
    lo = hi;
  });
  const mx = x(income);
  s.append(el("line", { x1: mx, x2: mx, y1: T - 8, y2: H - B, class: "you" }));
  s.append(el("text", { x: Math.min(Math.max(mx, 40), W - 40), y: H - 4, "text-anchor": "middle", class: "axis you-t" }, `you · ${short(income)}`));
  return s;
}

/** A plan's room as a bar: used, left, and anything over the limit. */
export function tank(used: number, left: number, over: number, label: string): SVGSVGElement {
  const W = 640, H = 26;
  const s = svg(W, H, label);
  s.setAttribute("preserveAspectRatio", "none");
  s.style.height = "16px";
  const total = Math.max(1, used + Math.max(left, 0) + over);
  const u = (used / total) * W, l = (Math.max(left, 0) / total) * W, o = (over / total) * W;
  s.append(el("rect", { x: 0, y: 4, width: W, height: 18, rx: 9, class: "tank-bg" }));
  if (u > 0) s.append(el("rect", { x: 0, y: 4, width: u, height: 18, rx: 9, class: "tank-used" }));
  if (o > 0) s.append(el("rect", { x: u + l, y: 4, width: o, height: 18, rx: 9, class: "tank-over" }));
  return s;
}

/** Savings over a lifetime: shaded band = bad-to-good returns, line = middle.
 *  Vertical line at retirement; dot = what you'd need that day. */
export function lifePath(path: { age: number; low: number; mid: number; high: number }[], retireAge: number, need: number, overlay?: number[] | null): SVGSVGElement {
  const W = 640, H = 220, L = 46, B = 24, T = 12;
  const s = svg(W, H, "Savings by age");
  s.style.maxWidth = "900px";
  const max = Math.max(1, need * 1.1, ...path.map((p) => p.high), ...(overlay ?? []));
  const a0 = path[0].age, a1 = path[path.length - 1].age;
  const x = (a: number) => L + ((a - a0) / Math.max(1, a1 - a0)) * (W - L - 8);
  const y = (v: number) => H - B - (v / max) * (H - B - T);
  for (const f of [0.5, 1]) {
    s.append(el("line", { x1: L, x2: W - 8, y1: y(max * f), y2: y(max * f), class: "grid" }));
    s.append(el("text", { x: L - 6, y: y(max * f) + 4, "text-anchor": "end", class: "axis" }, short(max * f)));
  }
  const band = path.map((p) => `${x(p.age)},${y(p.high)}`).join(" ") + " " + [...path].reverse().map((p) => `${x(p.age)},${y(p.low)}`).join(" ");
  s.append(el("polygon", { points: band, class: "band" }));
  s.append(el("polyline", { points: path.map((p) => `${x(p.age)},${y(p.mid)}`).join(" "), class: "mid" }));
  if (overlay) s.append(el("polyline", { points: overlay.map((v, k) => `${x(a0 + k)},${y(v)}`).join(" "), class: "alt" }));
  s.append(el("line", { x1: x(retireAge), x2: x(retireAge), y1: T, y2: H - B, class: "you" }));
  s.append(el("circle", { cx: x(retireAge), cy: y(need), r: 5, class: "need" }));
  s.append(el("text", { x: x(retireAge) - 8, y: y(need) - 10, "text-anchor": "end", class: "axis you-t" }, `need ${short(need)}`));
  for (let a = Math.ceil(a0 / 10) * 10; a <= a1; a += 10) s.append(el("text", { x: x(a), y: H - 6, "text-anchor": "middle", class: "axis" }, String(a)));
  return s;
}

/** Waterfall: last period's bar, each reason stepping up (more spent) or down (less),
 *  ending on this period's bar. Same order as the list under it. */
export function waterfall(start: { label: string; value: number }, steps: { label: string; value: number }[], end: { label: string; value: number }): SVGSVGElement {
  const rows = [{ ...start, kind: "base" }, ...steps.map((x) => ({ ...x, kind: x.value >= 0 ? "bad" : "good" })), { ...end, kind: "result" }];
  const W = 640, RH = 28, L = 150, R = 80;
  const s = svg(W, rows.length * RH + 8, "Where the change came from");
  s.style.maxWidth = "760px";
  let run = start.value;
  // Zoom in on the part that changed: start the scale a little below the lowest running total,
  // so a $30 step is visible next to a $3,000 month. The two total bars run off the left edge.
  const runs = [start.value, end.value, ...steps.map((_, i) => start.value + steps.slice(0, i + 1).reduce((a, x) => a + x.value, 0))];
  const span = Math.max(1, Math.max(...runs) - Math.min(...runs));
  const lo = Math.max(0, Math.min(...runs) - span * 0.6);
  const hi = Math.max(...runs, 1);
  const X = (v: number) => L + ((v - lo) / (hi - lo)) * (W - L - R);
  rows.forEach((r, i) => {
    const y = 4 + i * RH;
    let a: number, b: number;
    if (r.kind === "base" || r.kind === "result") { a = 0; b = r.value; }
    else { a = run; b = run + r.value; run = b; }
    const x0 = Math.max(L, X(Math.min(a, b))), x1 = Math.max(L + 2, X(Math.max(a, b)));
    s.append(el("text", { x: 0, y: y + 18, class: "axis lbl" }, r.label));
    s.append(el("rect", { x: x0, y: y + 5, width: Math.max(2, x1 - x0), height: 18, rx: 3, class: `st st-${r.kind}` }));
    const sign = r.kind === "base" || r.kind === "result" ? "" : r.value >= 0 ? "+" : "−";
    s.append(el("text", { x: x1 + 6, y: y + 18, class: "axis val" }, `${sign}${short(Math.abs(r.value))}`));
  });
  return s;
}
