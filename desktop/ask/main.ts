/* Ask: MindBot's own screens (Chat, Memory, Academy) in LifeThrift's Ask page, as a frame.
   The screens are MindBot's site/chat-view.ts, mind-view.ts and mind-map.ts at the pinned commit, unchanged; this file
   only joins them to LifeThrift (host.ts). Built into public/ask/app.js by ask/build.mjs. Never edit app.js. */
// @ts-nocheck: built by esbuild against the pinned package, not by the app's tsc
import * as mindbot from './mindbot/index.js';
import { makeHost, vaultStore, HELLO, HELP, CLEARS, MAP_EMPTY, type Bridge } from './host';
import { chatView } from 'mindbot-site/chat-view';
import { mindShell, chatHooks, type Shell } from 'mindbot-site/mind-view';
import { askedTwice } from 'mindbot-site/ask-twice';

const $ = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;
const lt: Bridge | undefined = (window.parent as any)?.ltAsk;
const fine = $('fine');

if (!lt) {
  fine.textContent = 'Open Ask from LifeThrift.';
  $<HTMLTextAreaElement>('q').placeholder = '';
} else {
  document.documentElement.dataset.theme = lt.theme() === 'dark' ? 'lt-dark' : 'lt';
  const kept = await lt.load();
  const vs = vaultStore(kept, all => lt.save(all), () => { fine.textContent = "Couldn't save what Ask learned to the vault."; fine.classList.add('warn'); });
  (window as any).ltFlush = vs.flush;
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
    storageKey: 'lifethrift.ask.chat', empty: greet.outerHTML, onBusy: hooks.onBusy,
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
