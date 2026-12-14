export interface Glossed {
    term: string;
    means: string;
}
export interface Pin {
    q: string;
    text: string;
    cites: {
        path: string;
        name: string;
        where: string;
        page?: number;
    }[];
    at: number;
}
export declare const KEYS: {
    readonly used: 'agent.used';
    readonly thread: 'agent.chat';
    readonly flows: 'agent.memory';
    readonly lessons: 'agent.lessons';
    readonly glossary: 'agent.glossary';
    readonly pins: 'agent.pins';
    readonly life: 'agent.life';
    readonly answers: 'agent.answers';
    readonly said: 'agent.said';
    readonly standing: 'agent.standing';
};
export type Part = keyof typeof KEYS;
/** Bytes each part may use (as stored: UTF-16 text, two bytes a character). */
export declare const BUDGET: Record<Part, number>;
/** Working memory while the app is open (the pieces of text searched, and their meaning numbers). */
export declare const RAM_BUDGET: {
    pieces: number;
    meaning: number;
};
export declare const read: <T>(p: Part) => T[];
/** Whether a part could not be read the last time (it is not saved over until it can be). */
export declare const unreadable: (p: Part) => boolean;
/** Saves a part, compacted under its budget. Returns false (and saves nothing) when a part only you remove from would
 *  go over: the glossary or pinned answers. */
export declare function store(p: Part, list: unknown[]): boolean;
export declare function usage(): {
    part: Part;
    used: number;
    budget: number;
    count: number;
}[];
export declare function clearPart(p: Part): void;
export declare const glossary: () => Glossed[];
export declare function teach(term: string, means: string): boolean;
/** Takes a word away; false when that could not be written. */
export declare function unteach(term: string): boolean;
/** A question with your words spelled out: "PO total" also searches "purchase order total". */
export declare function spelledOut(text: string): string;
/** "PO means purchase order", "remember that PO means purchase order", "by PO I mean purchase order", "when I say PO
 *  I mean purchase order", "PO is my word for purchase order", "PO is what I call a purchase order", "PO = purchase
 *  order". (Not "PO is purchase order": "is" says too many other things, "the rent is due" teaches nothing.) */
export declare function teaching(text: string): Glossed | null;
export declare const pins: () => Pin[];
export declare function pin(p: Pin): boolean;
export declare function unpin(at: number): void;
export declare class Capped<V> {
    private budget;
    private cost;
    private m;
    private used;
    constructor(budget: number, cost: (v: V) => number);
    get(k: string): V | undefined;
    /** Keeps a value; false when it is bigger than the whole budget (then not kept, and the rest stays). */
    set(k: string, v: V): boolean;
    private trim;
    get bytes(): number;
    clear(): void;
    /** A new budget (the memory governor lowers it under pressure, modes.ts); what is over it goes, oldest first. */
    cap(budget: number): void;
}
export declare const learningOn: () => boolean;
export declare function setLearning(on: boolean): void;
export interface Used {
    q: string;
    words: string[];
    path: string;
    name: string;
    page?: number;
    at: number;
    times: number; /** you said an answer from it was not right: it is left out for questions like this */
    wrong?: boolean; /** the line that was not right, and the version of the file it was in (only that line, in that version, is left out) */
    line?: string;
    ver?: number;
}
export declare const used: () => Used[];
/** You opened this source for this question: remembered (when learning is on). */
export declare function recordUse(q: string, path: string, name: string, page?: number): void;
/** You said an answer from this source was not right: it is left out for questions like this one from now on. */
export declare function recordMiss(q: string, path: string, name: string, page?: number, line?: string, ver?: number): void;
/** You asked again in other words after "I couldn't find that", and the new words found it: the word you changed MAY
 *  mean the new one ("finish" -> "terminate"). It is only offered: Ask asks before keeping it, since a rewording can be a
 *  different question ("revenue" is not "profit"). Only a change of one word for one or two is offered. */
export declare function suggestRephrase(before: string, after: string): Glossed | null;
export declare function unuse(at: number): void;
/** Files you opened before for questions like this one (most of the same words), and how much more they count. */
/** The lines you said were not right for questions like this one, each with its file and the version it was in. */
export declare function wrongFor(q: string): {
    path: string;
    line: string;
    ver?: number;
}[];
/** An opened file stops coming first after this long without being opened again for a question like it (H1-25). */
export declare const BOOST_DAYS = 180;
export declare function usedFor(q: string): Map<string, number>;
