// Ask: MindBot in a frame (public/ask, built by ask/build.mjs), served on its own origin (src-tauri/src/ask_origin.rs)
// so it can't reach this page, its storage or the app's API. It asks for the only three things it needs by message;
// money answers come from Rust (modules/ask), in whole cents; what MindBot keeps goes into the vault.
import { convertFileSrc } from "@tauri-apps/api/core";
import { call } from "../api";
import { h } from "../ui";

/** MindBot's namespace (space: 'lifethrift') in this page's storage, from before Ask had its own origin. */
const NS = "lifethrift.";
const SRC = convertFileSrc("index.html", "ask");
const ORIGIN = new URL(SRC).origin;

const frame = () => document.querySelector<HTMLIFrameElement>("iframe.ask-frame");
const theme = () => document.documentElement.dataset.theme ?? "light";

/** What the frame may ask for: nothing else is answered. */
const CALLS: Record<string, (arg: unknown) => Promise<unknown>> = {
  money: (q) => call("ask_money", { q }),
  load: () => call("ask_mind_get"),
  save: (mind) => call("ask_mind_set", { mind }),
};

let listening = false;
const waiting = new Map<number, () => void>();
let next = 1;

function listen() {
  if (listening) return;
  listening = true;
  addEventListener("message", async (e: MessageEvent) => {
    const f = frame();
    if (!f || e.source !== f.contentWindow || e.origin !== ORIGIN || typeof e.data !== "object" || !e.data) return;
    const m = e.data as { lt?: string; id?: number; method?: string; arg?: unknown };
    if (m.lt === "flushed" && typeof m.id === "number") { waiting.get(m.id)?.(); waiting.delete(m.id); return; }
    if (m.lt !== "call" || typeof m.id !== "number" || typeof m.method !== "string" || !Object.prototype.hasOwnProperty.call(CALLS, m.method)) return;
    let reply: Record<string, unknown>;
    try { reply = { lt: "reply", id: m.id, ok: true, value: await CALLS[m.method](m.arg) }; }
    catch (err) { reply = { lt: "reply", id: m.id, ok: false, error: String(err) }; }
    f.contentWindow?.postMessage(reply, ORIGIN);
  });
}

export default async function ask(root: HTMLElement) {
  listen();
  root.append(h("iframe", {
    class: "ask-frame", title: "Ask", src: `${SRC}?theme=${theme() === "dark" ? "dark" : "light"}`,
    // Its own origin already walls it off; this also stops it opening windows or navigating the app. Its chat is a
    // form (Enter and the send button), which sends nowhere: Ask's CSP has form-action 'none'.
    sandbox: "allow-scripts allow-same-origin allow-forms", allow: "clipboard-write; focus-without-user-activation",
  }));
}

/** Save what Ask learned now (before leaving the page or locking). Gives up after 3 s rather than block the lock. */
export async function flushAsk() {
  const w = frame()?.contentWindow;
  if (!w) return;
  const id = next++;
  await new Promise<void>((done) => {
    waiting.set(id, done);
    w.postMessage({ lt: "flush", id }, ORIGIN);
    setTimeout(() => { waiting.delete(id); done(); }, 3000);
  });
}

/** The light / dark switch, for an open Ask. */
export function askTheme(t: string) {
  frame()?.contentWindow?.postMessage({ lt: "theme", theme: t === "dark" ? "dark" : "light" }, ORIGIN);
}

/** Clears what an Ask from before its own origin could have left in this page's storage (its chat log), at every
 *  lock and start. Ask's own origin keeps nothing: the chat is kept in memory only, and Ask clears its storage as
 *  it starts. */
export function wipeAskTraces() {
  for (const s of [localStorage, sessionStorage]) {
    try { for (const k of Object.keys(s)) if (k.startsWith(NS)) s.removeItem(k); } catch {}
  }
  try { indexedDB.deleteDatabase("lifethrift-ask"); } catch {}
}