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
export const HELP = 'Try "what did I spend on groceries last month", "can I afford $400", "what bills are due", "how are my goals".';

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

/** MindBot's KeptStore over what the vault holds: read once, written back shortly after each change. */
export function vaultStore(initial: Record<string, string>, save: (all: Record<string, string>) => Promise<void>, failed: (e: unknown) => void) {
  const m = new Map(Object.entries(initial));
  let timer: ReturnType<typeof setTimeout> | undefined, dirty = false, last: Promise<void> = Promise.resolve();
  const flush = (): Promise<void> => {
    if (timer !== undefined) { clearTimeout(timer); timer = undefined; }
    if (!dirty) return last;
    dirty = false;
    last = save(Object.fromEntries(m)).catch(e => { dirty = true; failed(e); });
    return last;
  };
  const later = () => { dirty = true; if (timer !== undefined) clearTimeout(timer); timer = setTimeout(() => void flush(), 400); };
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
