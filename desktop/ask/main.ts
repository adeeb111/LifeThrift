/* Ask: MindBot's own screens (Chat, Memory) in LifeThrift's Ask page, as a frame. No Academy: its school subjects (English,
   Geography…) have no place in a money app, and studying would only cost CPU (public/ask/index.html has no tab for it).
   The screens are MindBot's site/chat-view.ts, mind-view.ts and mind-map.ts at the pinned commit, unchanged; this file
   only joins them to LifeThrift (host.ts). Built into public/ask/app.js by ask/build.mjs. Never edit app.js. */
// @ts-nocheck: built by esbuild against the pinned package, not by the app's tsc
import * as mindbot from './mindbot/index.js';
import { makeHost, vaultStore, HELLO, HELP, CLEARS, MAP_EMPTY, type Bridge } from './host';
import { chatView } from 'mindbot-site/chat-view';
import { mindShell, chatHooks, type Shell } from 'mindbot-site/mind-view';
import { askedTwice } from 'mindbot-site/ask-twice';

const $ = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;
const fine = $('fine');

/* Ask has its own origin (LifeThrift's ask:// protocol): it reaches LifeThrift only by message, to the page that holds
   it, and only for money(), load() and save(). Shown anywhere else (no LifeThrift around it), it does nothing. */
const host = location.ancestorOrigins?.[0];
const inApp = window.parent !== window && !!host && /^(http:\/\/localhost:5173|https?:\/\/tauri\.localhost|tauri:\/\/localhost)$/.test(host);
let theme = new URLSearchParams(location.search).get('theme') === 'dark' ? 'dark' : 'light';
const pending = new Map<number, { ok: (v: unknown) => void; no: (e: Error) => void }>();
let nextId = 1;
const ask = (method: string, arg?: unknown) => new Promise<any>((ok, no) => {
  const id = nextId++;
  pending.set(id, { ok, no });
  window.parent.postMessage({ lt: 'call', id, method, arg }, host!);
});
let onFlush: () => Promise<void> = async () => {};
const setTheme = (t: string) => { document.documentElement.dataset.theme = t === 'dark' ? 'lt-dark' : 'lt'; };
if (inApp) {
  addEventListener('message', (e: MessageEvent) => {
    if (e.source !== window.parent || e.origin !== host || typeof e.data !== 'object' || !e.data) return;
    const m = e.data;
    if (m.lt === 'reply') { const p = pending.get(m.id); pending.delete(m.id); if (p) m.ok ? p.ok(m.value) : p.no(new Error(String(m.error))); }
    else if (m.lt === 'theme') { theme = m.theme === 'dark' ? 'dark' : 'light'; setTheme(theme); }
    else if (m.lt === 'flush') void onFlush().finally(() => window.parent.postMessage({ lt: 'flushed', id: m.id }, host!));
  });
  // This origin is Ask's alone and keeps nothing between visits.
  try { localStorage.clear(); sessionStorage.clear(); indexedDB.deleteDatabase('lifethrift-ask'); } catch { /* none */ }
}
const lt: Bridge | undefined = inApp ? {
  money: q => ask('money', q), load: () => ask('load'), save: all => ask('save', all), theme: () => theme,
} : undefined;

if (!lt) {
  fine.textContent = 'Open Ask from LifeThrift.';
  $<HTMLTextAreaElement>('q').placeholder = '';
} else {
  setTheme(lt.theme());
  const kept = await lt.load();
  const vs = vaultStore(kept, all => lt.save(all), () => { fine.textContent = "Couldn't save what Ask learned to the vault."; fine.classList.add('warn'); });
  onFlush = vs.flush;
  addEventListener('pagehide', () => void vs.flush());

  const bot = mindbot.createMindBot({ host: makeHost(lt), space: 'lifethrift', store: vs.store, autoStudy: false, languages: ['en'] });
  let shell: Shell | undefined;
  const q = $<HTMLTextAreaElement>('q');
  const hooks = chatHooks(() => shell, q);
  const greet = document.createElement('div'); greet.className = 'empty';
  greet.innerHTML = '<p><b></b></p><p></p><p class="muted"></p>';
  greet.querySelector('b')!.textContent = HELLO;
  greet.querySelectorAll('p')[1].textContent = HELP;
  greet.querySelectorAll('p')[2].textContent = CLEARS;
  const view = chatView({
    chat: $('chat'), form: $<HTMLFormElement>('ask'), q, bot: Promise.resolve(bot), docs: async () => [],
    storageKey: 'lifethrift.ask.chat', keep: 'none', empty: greet.outerHTML, onBusy: hooks.onBusy,
    afterTurn: t => { hooks.afterTurn(t); void vs.flush(); }, chipsFor: t => hooks.chipsFor(t),
  });
  shell = mindShell({ bot: Promise.resolve(bot), q, bar: $('bar'), chat: $('chat'), words: { mapEmpty: MAP_EMPTY } });
  view.draw();

  $('copy').addEventListener('click', async () => {
    const s = $('copy').querySelector('span')!;
    try { await navigator.clipboard.writeText(view.text()); s.textContent = 'Copied'; } catch { s.textContent = "Couldn't copy"; }
    setTimeout(() => { s.textContent = 'Copy'; }, 1500);
  });
  $<HTMLButtonElement>('forget').addEventListener('click', async () => {
    if (!askedTwice($('forget'), 'Forget all?')) return;
    await bot.forget(); view.clear(); await vs.flush();
  });
  // The box is off in the page until here: an Enter pressed while MindBot loads would add a newline and send nothing.
  q.disabled = false; $<HTMLButtonElement>('send').disabled = false;
  q.placeholder = 'Ask about your money';
  q.value = q.value.trim();
  q.focus();
}
