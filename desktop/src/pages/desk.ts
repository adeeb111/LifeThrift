// Notes and tasks. Notes save as you type and keep earlier versions; tasks are one
// list you can see as a list, a board or a calendar.
import { call, exec, pickFolder } from "../api";
import { busy, empty, field, h, icon, isoToday, modal, shortDate, tabs, toast } from "../ui";

let tab = "notes";
let view = "list";
let openId: string | null = null;
let q = "";
let month = isoToday().slice(0, 7);

const now = () => new Date().toISOString();
/** The open note's save, so lock and close can flush it first. */
export let flushNote: (() => Promise<void>) | null = null;
window.addEventListener("beforeunload", () => { void flushNote?.(); });
const run = (body: Record<string, unknown>) => exec("desk", { ...body });

export default async function desk(root: HTMLElement) {
  const redo = () => { root.replaceChildren(); desk(root); };
  root.append(h("header", { class: "page" }, h("h1", {}, "Notes & tasks"), h("div", { class: "spacer" }),
    h("button", { class: "btn", title: "Markdown files and a CSV, into a folder you pick", onclick: async () => {
      const dir = await pickFolder();
      if (dir) { const r = await call("desk_export", { dir }); toast(`${r.files} files saved in a new folder: ${r.dir}`); }
    } }, icon("download"), "Export")));
  root.append(tabs([["notes", "Notes", "file"], ["tasks", "Tasks", "check"]], tab, (k) => { tab = k; redo(); }));
  const body = h("div", {}, busy());
  root.append(body);
  await (tab === "notes" ? notes(body) : tasks(body));
}

// ---------------------------------------------------------------- notes

async function notes(body: HTMLElement) {
  const list: any[] = await call("desk_notes", { q });
  const again = () => notes(body);
  const search = h("input", { placeholder: "Search", value: q }) as HTMLInputElement;
  search.addEventListener("keydown", (e) => { if (e.key === "Enter") { q = search.value; again(); } });
  const current = list.find((n) => n.id === openId) ?? null;
  const side = h("div", { class: "card", style: "padding:8px;display:grid;gap:4px;align-content:start" },
    h("div", { style: "display:flex;gap:6px" }, search, h("button", { class: "btn primary", title: "New note", "aria-label": "New note", onclick: () => { openId = crypto.randomUUID(); again(); } }, icon("plus"))),
    ...list.map((n) => h("button", { class: `btn ghost${n.id === openId ? " on" : ""}`, style: "justify-content:flex-start;text-align:left", onclick: () => { openId = n.id; again(); } },
      n.pinned ? icon("star") : icon("file"), h("span", { style: "overflow:hidden;text-overflow:ellipsis;white-space:nowrap" }, n.title || "Untitled"))));
  const main = h("div", {});
  body.replaceChildren(h("div", { style: "display:grid;grid-template-columns:240px 1fr;gap:14px;align-items:start" }, side, main));
  if (current) editor(main, current, again);
  else if (openId) editor(main, null, again);
  else main.replaceChildren(empty(list.length ? "Pick a note" : "No notes yet. Press + to start one."));
}

function editor(host: HTMLElement, n: any | null, again: () => void) {
  const id = n?.id ?? openId ?? crypto.randomUUID();
  openId = id;
  const title = h("input", { value: n?.title ?? "", placeholder: "Title", style: "font-size:1.2rem;font-weight:600;width:100%" }) as HTMLInputElement;
  const text = h("textarea", { rows: 22, style: "width:100%;resize:vertical;font-family:inherit;line-height:1.5", placeholder: "Write…" }, n?.body ?? "") as HTMLTextAreaElement;
  const state = h("span", { class: "small muted" }, n ? `Saved ${shortDate(n.updated_at.slice(0, 10))}` : "");
  let timer: number | undefined;
  let last = `${title.value}\u0000${text.value}`;
  // Autosave a moment after you stop typing (and when you leave the box).
  const save = async () => {
    clearTimeout(timer);
    const cur = `${title.value}\u0000${text.value}`;
    if (cur === last || (!title.value.trim() && !text.value.trim())) return;
    try { await run({ cmd: "save_note", id, title: title.value, body: text.value, folder: "", at: now() }); last = cur; state.textContent = "Saved"; }
    catch (e) { state.textContent = String(e); }
  };
  // Each save is kept in the vault's history, so save after a pause, not on every keystroke.
  let first = 0;
  const later = () => {
    state.textContent = "…";
    clearTimeout(timer);
    first ||= Date.now();
    if (Date.now() - first > 30_000) { first = 0; save(); return; }
    timer = window.setTimeout(() => { first = 0; save(); }, 4000);
  };
  title.addEventListener("input", later);
  text.addEventListener("input", later);
  title.addEventListener("blur", save);
  text.addEventListener("blur", save);
  // Don't lose the last few seconds of typing on lock or close.
  flushNote = save;
  host.replaceChildren(h("div", { class: "card", style: "display:grid;gap:8px" },
    h("div", { style: "display:flex;gap:6px;align-items:center" }, title,
      n ? h("button", { class: "btn icon ghost", title: n.pinned ? "Unpin" : "Pin", "aria-label": "Pin", onclick: async () => { await run({ cmd: "pin_note", id, pinned: !n.pinned }); again(); } }, icon("star")) : null,
      n ? h("button", { class: "btn icon ghost", title: `History (${n.versions})`, "aria-label": "History", onclick: () => history(n, again) }, icon("clock")) : null,
      n ? h("button", { class: "btn icon ghost", title: "Delete", "aria-label": "Delete", onclick: async () => {
        await run({ cmd: "delete_note", id });
        openId = null;
        toast("Note deleted", false, { label: "Undo", icon: "x", run: async () => { await run({ cmd: "restore_note", id }); openId = id; again(); } });
        again();
      } }, icon("trash")) : null),
    text, state));
  (n ? text : title).focus();
}

async function history(n: any, again: () => void) {
  const vs: any[] = await call("desk_versions", { id: n.id });
  const preview = h("pre", { style: "white-space:pre-wrap;max-height:300px;overflow:auto;margin:0" });
  let pick = vs[0];
  const show = (v: any) => { pick = v; preview.textContent = v.body; };
  show(vs[0]);
  const listEl = h("div", { class: "grid", style: "gap:2px;max-height:300px;overflow:auto" }, ...vs.map((v) => h("button", { class: "btn ghost", style: "justify-content:flex-start", onclick: () => show(v) },
    `${new Date(v.saved_at).toLocaleString()}`)));
  await modal("History", h("div", { style: "display:grid;grid-template-columns:200px 1fr;gap:10px;min-width:620px" }, listEl, preview),
    [{ label: "Put this one back", primary: true, run: async () => { await run({ cmd: "restore_version", note_id: n.id, version: pick.version, at: now() }); toast("Restored. The text it replaced is in History too."); again(); } }]);
}

// ---------------------------------------------------------------- tasks

const COLS: [string, string][] = [["todo", "To do"], ["doing", "Doing"], ["done", "Done"]];

async function tasks(body: HTMLElement) {
  const all: any[] = await call("desk_tasks");
  const again = () => tasks(body);
  const add = (due: string | null = null) => editTask(null, due, again);
  const switcher = h("div", { style: "display:flex;gap:6px;margin-bottom:12px" },
    ...[["list", "List", "list"], ["board", "Board", "chart"], ["calendar", "Calendar", "calendar"]].map(([k, l, ic]) =>
      h("button", { class: `btn${view === k ? " primary" : ""}`, "aria-pressed": String(view === k), onclick: () => { view = k; again(); } }, icon(ic), l)),
    h("span", { class: "spacer" }), h("button", { class: "btn primary", onclick: () => add() }, icon("plus"), "Task"));
  const content = view === "board" ? board(all, again) : view === "calendar" ? calendar(all, add, again) : list(all, again);
  body.replaceChildren(switcher, all.length || view === "calendar" ? content : empty("No tasks yet"));
}

const move = (t: any, status: string, position: number) => run({ cmd: "move_task", id: t.id, status, position, at: now() });

function taskRow(t: any, again: () => void): HTMLElement {
  const box = h("input", { type: "checkbox", checked: t.status === "done", "aria-label": "Done" }) as HTMLInputElement;
  box.addEventListener("change", async () => { await move(t, box.checked ? "done" : "todo", 0); again(); });
  const late = t.due_on && t.status !== "done" && t.due_on < isoToday();
  return h("div", { class: `row${t.status === "done" ? " muted" : ""}` }, box,
    h("span", { class: "grow click", onclick: () => editTask(t, null, again) }, t.title),
    t.due_on ? h("span", { class: `tag${late ? " warn" : ""}` }, shortDate(t.due_on)) : null);
}

function list(all: any[], again: () => void): HTMLElement {
  return h("div", { class: "grid", style: "gap:14px" }, ...COLS.map(([k, label]) => {
    const rows = all.filter((t) => t.status === k);
    return rows.length ? h("section", { class: "card" }, h("h3", {}, label), ...rows.map((t) => taskRow(t, again))) : null;
  }));
}

function board(all: any[], again: () => void): HTMLElement {
  let dragged: any = null;
  return h("div", { class: "grid g3", style: "align-items:start" }, ...COLS.map(([k, label]) => {
    const cards = all.filter((t) => t.status === k);
    const col = h("section", { class: "card", style: "min-height:200px;display:grid;gap:6px;align-content:start" }, h("h3", {}, `${label} · ${cards.length}`),
      ...cards.map((t) => {
        const c = h("div", { class: "card click", draggable: "true", "data-id": t.id, "aria-label": `${t.title}, ${label}`, style: "padding:8px;cursor:grab", onclick: () => editTask(t, null, again) },
          h("div", {}, t.title), t.due_on ? h("div", { class: "small muted" }, shortDate(t.due_on)) : null);
        c.addEventListener("dragstart", () => { dragged = t; c.style.opacity = "0.5"; });
        c.addEventListener("dragend", () => { c.style.opacity = ""; });
        return c;
      }));
    col.addEventListener("dragover", (e) => e.preventDefault());
    col.addEventListener("drop", async (e) => {
      e.preventDefault();
      if (!dragged) return;
      // Place by where it was dropped among the cards in this column.
      const y = (e as DragEvent).clientY;
      // Count the cards above the drop point, leaving out the one being moved.
      const above = [...col.querySelectorAll<HTMLElement>(".card")].filter((x) => x.dataset.id !== dragged.id && x.getBoundingClientRect().top + x.offsetHeight / 2 < y).length;
      await move(dragged, k, above);
      again();
    });
    return col;
  }));
}

function calendar(all: any[], add: (due: string) => void, again: () => void): HTMLElement {
  const [y, m] = month.split("-").map(Number);
  const first = new Date(y, m - 1, 1);
  const days = new Date(y, m, 0).getDate();
  const lead = (first.getDay() + 6) % 7; // weeks start Monday
  const pad = (n: number) => String(n).padStart(2, "0");
  const shift = (d: number) => { const t = new Date(y, m - 1 + d, 1); month = `${t.getFullYear()}-${pad(t.getMonth() + 1)}`; again(); };
  const cells: (HTMLElement | null)[] = Array.from({ length: lead }, () => h("div", {}));
  for (let d = 1; d <= days; d++) {
    const iso = `${month}-${pad(d)}`;
    const due = all.filter((t) => t.due_on === iso);
    cells.push(h("div", { class: "card", style: `padding:6px;min-height:78px;${iso === isoToday() ? "outline:2px solid var(--accent)" : ""}` },
      h("div", { style: "display:flex" }, h("span", { class: "small muted grow" }, String(d)), h("button", { class: "btn icon ghost", "aria-label": `Add task on ${iso}`, title: "Add", onclick: () => add(iso) }, icon("plus"))),
      ...due.map((t) => h("div", { class: `small click${t.status === "done" ? " muted" : ""}`, style: t.status === "done" ? "text-decoration:line-through" : "", onclick: () => editTask(t, null, again) }, t.title))));
  }
  return h("div", {},
    h("div", { style: "display:flex;gap:8px;align-items:center;margin-bottom:8px" },
      h("button", { class: "btn icon ghost", "aria-label": "Previous month", style: "transform:scaleX(-1)", onclick: () => shift(-1) }, icon("chevron")),
      h("b", {}, first.toLocaleDateString(undefined, { month: "long", year: "numeric" })),
      h("button", { class: "btn icon ghost", "aria-label": "Next month", onclick: () => shift(1) }, icon("chevron"))),
    h("div", { style: "display:grid;grid-template-columns:repeat(7,1fr);gap:6px" },
      ...["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"].map((d) => h("div", { class: "small muted" }, d)), ...cells));
}

async function editTask(t: any | null, due: string | null, again: () => void) {
  const title = h("input", { value: t?.title ?? "" }) as HTMLInputElement;
  const date = h("input", { type: "date", value: t?.due_on ?? due ?? "" }) as HTMLInputElement;
  const notes = h("textarea", { rows: 3 }, t?.notes ?? "") as HTMLTextAreaElement;
  // Status here too, so the board works without dragging (keyboard, touch).
  const status = h("select", {}, ...COLS.map(([k, l]) => h("option", { value: k, selected: (t?.status ?? "todo") === k }, l))) as HTMLSelectElement;
  const id = t?.id ?? crypto.randomUUID();
  await modal(t ? "Task" : "New task", h("div", { class: "grid", style: "gap:8px" }, field("What", title), field("Due", date), field("Status", status), field("Notes", notes)),
    [...(t ? [{ label: "Delete", run: async () => {
        await run({ cmd: "delete_task", id });
        toast("Task deleted", false, { label: "Undo", icon: "x", run: async () => { await run({ cmd: "restore_task", id }); again(); } });
        again();
      } }] : []),
     { label: "Save", primary: true, run: async () => {
      await run({ cmd: "save_task", id, title: title.value, notes: notes.value || null, due_on: date.value || null, note_id: t?.note_id ?? null, at: now() });
      if (status.value !== (t?.status ?? "todo")) await move({ id }, status.value, 0);
      again();
    } }]);
}
