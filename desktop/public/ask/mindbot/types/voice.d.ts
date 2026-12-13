export interface Card {
    q: string;
    a: string;
    year?: number;
    asked?: boolean;
    at: number;
}
export declare const lifeGet: (q: string) => Card | undefined;
/** Keeps a card (a = null takes it away). */
export declare function lifeSet(q: string, a: string | null, more?: Partial<Card>): boolean;
/** Your own line for a moment ("done.file") or for words you say ("said:thanks"), if you gave one. */
export declare const lineFor: (key: string) => string | undefined;
/** Whether Ask makes small talk (you can say "no small talk"). */
export declare const talkOn: () => boolean;
export declare const MOMENTS: [string, string, RegExp][];
export declare const MOMENT_NAME: Record<string, string>;
/** Ask's own words for a moment, when you have given it none: what the app shows (a toast, a busy card) uses this. */
export declare const MOMENT_LINES: Record<string, string[]>;
/** "8", "8pm", "20:30", "8:15 am" as "HH:MM", or null. */
export declare function timeOf(s: string): string | null;
export interface Every {
    rule: string;
    at: string;
    what: string;
}
export type Instruction = {
    kind: 'name';
    name: string;
} | {
    kind: 'line';
    key: string;
    words: string;
} | {
    kind: 'wish';
    md: string;
    what: string;
    how: 'wish' | 'remind' | 'say';
    once: boolean;
} | {
    kind: 'told';
} | {
    kind: 'talk';
    on: boolean;
} | {
    kind: 'forget';
    q: string;
} | {
    kind: 'fact';
    text: string;
} | {
    kind: 'every';
    every: Every;
};
/** What a message asks of Ask's voice, or null. `lastKey` is the moment Ask last spoke for ("say it like ... instead"). */
export declare function instruction(text: string, lastKey?: string, mdOf?: (s: string) => string | null): Instruction | null;
export declare const norm: (s: string) => string;
/** What you told Ask about how it talks and about your dates, newest first: [label, card]. */
export declare function told(sayDate: (md: string) => string): {
    label: string;
    q: string;
}[];
/** Takes away one thing you told Ask. */
export declare const forget: (q: string) => boolean;
export declare const everyOf: (c: Card) => Every | null;
export declare const ruleSay: (r: string) => string;
/** The repeating reminders you set. */
export declare const reminders: () => {
    q: string;
    e: Every;
}[];
/** Whether a reminder's day is today. */
export declare function onDay(rule: string, d: Date): boolean;
/** The notes kept with "remember …" that a phrase names: every word it names is in the note. */
export declare function factCards(phrase: string): Card[];
/** Forgets the notes a phrase names; how many. */
/** Forgets the notes kept at or after a time (their key holds when they were made). */
export declare function forgetFactsSince(since: number, until?: number): number;
export declare function forgetFacts(phrase: string): number;
/** What you told Ask to keep that a question is about ("what's my blood pressure pill?"), best first. */
export declare function factsAbout(question: string): string[];
