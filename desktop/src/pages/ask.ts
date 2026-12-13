// Ask: MindBot in a frame (public/ask, built by ask/build.mjs). Money answers come from Rust (modules/ask),
// in whole cents; what MindBot keeps goes into the vault. The frame loads only when this page opens.
import { call } from "../api";
import { h } from "../ui";

/** MindBot's namespace (space: 'lifethrift'); the chat log is "lifethrift.ask.chat". */
const NS = "lifethrift.";

type Frame = Window & { ltFlush?: () => Promise<void> };
const frame = () => document.querySelector<HTMLIFrameElement>("iframe.ask-frame");

export default async function ask(root: HTMLElement) {
  (window as any).ltAsk = {
    money: (q: Record<string, unknown>) => call("ask_money", { q }),
    load: () => call<Record<string, string>>("ask_mind_get"),
    save: (mind: Record<string, string>) => call("ask_mind_set", { mind }),
    theme: () => document.documentElement.dataset.theme ?? "light",
  };
  root.append(h("iframe", { class: "ask-frame", src: "/ask/index.html", title: "Ask" }));
}

/** Save what Ask learned now (before leaving the page or locking). */
export async function flushAsk() {
  await ((frame()?.contentWindow as Frame | null)?.ltFlush?.() ?? Promise.resolve()).catch(() => {});
}

/** The light / dark switch, for an open Ask. */
export function askTheme(t: string) {
  const d = frame()?.contentDocument?.documentElement;
  if (d) d.dataset.theme = t === "dark" ? "lt-dark" : "lt";
}

/** What MindBot leaves in the browser's own storage (its chat log; anything kept for a session or from files):
 *  cleared at every lock and every start, so none of it outlives an unlocked vault. */
export function wipeAskTraces() {
  // Everything under MindBot's namespace (the app's own keys have no prefix): the chat log and anything else.
  for (const s of [localStorage, sessionStorage]) {
    try { for (const k of Object.keys(s)) if (k.startsWith(NS)) s.removeItem(k); } catch {}
  }
  try { indexedDB.deleteDatabase("lifethrift-ask"); } catch {}
}
