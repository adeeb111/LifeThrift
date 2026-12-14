export type State = 'verified' | 'inferred' | 'closest' | 'contradictory';
export interface Check {
    label: string;
    ok: boolean;
}
/** Amounts of money in a line, each with its currency and sign ("-$500" is not "$500", "€500" is not "$500"). */
export declare function money(s: string): {
    n: number;
    cur: string;
}[];
/** Counts in a line ("12 invoices", "50%", "30 minutes", "10kg", "three pages", "1.5k pages"), each a number and what it counts. */
export declare function counts(s: string): {
    n: number;
    of: string;
}[];
/** What a question asks for: a date, an amount, a count, or something else. The words it starts with decide; else the
 *  thing it names, which is the last such word before what it is of or for ("the total number of pages" is a count,
 *  "the deadline for the payment" a date: review 1, T11-34). */
export declare function asksFor(q: string): 'date' | 'money' | 'count' | null;
/** The kind of value a question asks for, with the words it asks with ("cost" in "what does the roof cost", "start
 *  date"): how it asks, not what it is about, so a search weighs them nothing when no file has them (find.ts). */
export declare function askedValue(q: string): {
    kind: 'date' | 'money' | 'count';
    words: string;
} | null;
/** Lines from different files that give different values for what was asked: the files disagree. */
export declare function disagree(q: string, lines: {
    text: string;
    path: string;
}[]): boolean;
/** The state of an answer, and the checks behind it. */
export declare function judge(o: {
    from: 'model' | 'files';
    text: string;
    sources: string[];
    numbersChecked: boolean;
    quotesChecked: boolean;
    contradictory: boolean;
    hidden: number; /** words asked about that no file has */
    absent?: string[]; /** the field the lines give, when it is not the one asked about */
    otherField?: string; /** only the user's own pinned notes answer */
    note?: boolean; /** values differ by file date (newest first) */
    changed?: boolean; /** words asked that no file has, the lines found by meaning only */
    meant?: string[];
}): {
    state: State;
    checks: Check[];
};
/** The most parts a question is split into; past that it is answered as one (each part is a search, and with a model a
 *  call of its own). */
export declare const MOST_PARTS = 8;
/** Parts of a question that asks more than one thing ("what is the rent and when does the lease end?", "…; when…",
 *  "…, when…", "…! When…", "… and tell me…"). */
export declare function parts(q: string): string[];
