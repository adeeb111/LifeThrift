/* Ask: what LifeThrift gives MindBot (its Host), and where MindBot keeps what it learns.
   MindBot reads a money question (kind, amount, time, what it is about); LifeThrift answers it in Rust from the vault, in
   whole cents (modules/ask), or says null. MindBot never works out someone's money itself.
   What MindBot keeps goes into the encrypted vault (one device-local value), never the browser's storage. */

/** The calls the LifeThrift page gives the Ask frame (window.parent.ltAsk, set by src/pages/ask.ts). */
export interface Bridge {
  money(q: Record<string, unknown>): Promise<{ answer: string; why: string[]; check: string | null } | null>;
  load(): Promise<Record<string, string>>;
  save(all: Record<string, string>): Promise<void>;
  theme(): string;
}

const ymd = (d?: Date) => d ? `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}` : undefined;

export const HELLO = 'Ask about your money.';
/* only questions the pinned MindBot reads: "what bills are due" and "how are my goals" wait for MB-L01 and MB-L02 */
export const HELP = 'Try "what did I spend on groceries last month", "can I afford $400", "what bills do I have due", "how much did I send home this year".';
/** The chat is cleared at every lock (src/pages/ask.ts wipeAskTraces); what Ask was told to remember stays. */
export const CLEARS = 'The chat clears when you lock. What you tell it to remember stays, in the vault.';
/** Memory's map with nothing in it. */
export const MAP_EMPTY = 'What you tell Ask to remember shows here.';

export function makeHost(lt: Bridge) {
  return {
    name: 'LifeThrift',
    languages: ['en'],
    actsOnFiles: false,
    /* the conversation is not kept between visits: a chat about money would sit outside the vault */
    keepConversation: false,
    about: 'Ask, inside LifeThrift. I answer from your own records, in exact sums. No AI model. Nothing leaves this PC.',
    help: HELP,
    words: { hello: `Hi. ${HELLO}`, nothingTold: 'Nothing yet. Tell me something to remember.', otherLanguage: 'I only understand English.' },
    money: async (q: { kind: string; said: string; amount?: { minor: number; currency: string | null }; from?: Date; to?: Date; when?: string; about?: string }) => {
      const r = await lt.money({
        kind: q.kind, said: q.said, amount_minor: q.amount?.minor ?? null, amount_currency: q.amount?.currency ?? null,
        from: ymd(q.from), to: ymd(q.to), when: q.when ?? null, about: q.about ?? null,
      });
      return r ? { answer: r.answer, why: r.why, ...(r.check ? { check: r.check } : {}) } : null;
    },
  };
}

/** MindBot's KeptStore over what the vault holds: read once, written back as soon as a change is made. The changes of
 *  one step (several keys at once) go in one write; one write at a time, in order, so a later one never loses to an
 *  earlier one. main.ts also flushes after every turn, before the next question can be sent. */
export function vaultStore(initial: Record<string, string>, save: (all: Record<string, string>) => Promise<void>, failed: (e: unknown) => void) {
  const m = new Map(Object.entries(initial));
  let queued = false, dirty = false, last: Promise<void> = Promise.resolve();
  const flush = (): Promise<void> => {
    if (!dirty) return last;
    dirty = false;
    last = last.then(() => save(Object.fromEntries(m))).catch(e => { dirty = true; failed(e); });
    return last;
  };
  const later = () => { dirty = true; if (queued) return; queued = true; queueMicrotask(() => { queued = false; void flush(); }); };
  return {
    store: {
      getItem: (k: string) => m.get(k) ?? null,
      setItem: (k: string, v: string) => { m.set(k, String(v)); later(); },
      removeItem: (k: string) => { if (m.delete(k)) later(); },
      keys: (prefix: string) => [...m.keys()].filter(k => k.startsWith(prefix)),
    },
    flush,
  };
}
