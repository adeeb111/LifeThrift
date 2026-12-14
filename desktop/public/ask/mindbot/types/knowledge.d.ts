import type { Doc } from './find';
export interface Src {
    path: string;
    name: string;
    where: string;
}
export interface Fact3 extends Src {
    s: string;
    p: string;
    o: string;
}
export interface Def extends Src {
    term: string;
    text: string;
}
export interface Quote extends Src {
    text: string;
    tags: string[];
}
export interface Know {
    at: number;
    facts: Fact3[];
    defs: Record<string, Def>;
    /** other files' definitions of a term, when they say something else (review 1, H1-7: a disagreement is shown, never
     *  settled by which file was read first) */
    also?: Record<string, Def[]>;
    /** names that recur (people, places, companies, characters): how often, in which files */
    names: Record<string, {
        n: number;
        files: string[];
    }>;
    /** names that go together, strongest first */
    near: Record<string, string[]>;
    quotes: Quote[];
    /** the files read as books (long prose), kept apart from your paperwork */
    books: string[];
}
/** The file's lines put back into records: a quoted cell that runs over several lines is one record, at the place of
 *  its first line (a quote never closed stops joining after 50 lines). */
export declare function csvRecords(lines: {
    where: string;
    text: string;
}[], sep: string): {
    where: string;
    text: string;
}[];
/** One CSV line's cells: a quoted cell keeps its separators and line's quotes ("Acme, Inc." is one cell; "" is "). */
export declare function csvCells(line: string, sep: string): string[];
/** Everything learned from these files. `pause` yields to the app between files (the reading stays gentle). */
export declare function learnKnowledge(docs: Doc[], pause?: () => Promise<unknown>, now?: number): Promise<Know>;
export declare function saveKnow(k: Know): Promise<boolean>;
/** Reads what was learned into memory (once a session; Ask calls it before answering). */
export declare function loadKnow(): Promise<Know | null>;
export declare function know(): Know | null;
export declare function forgetKnow(): Promise<void>;
/** Takes one file out of what was learned across your files (forget.ts): its facts, definitions, quotes, and the
 *  names only it gave. Whether anything went. */
export declare function forgetKnowFrom(path: string): Promise<boolean>;
/** What was learned, without what came from the files `isIt` picks. */
export declare function withoutFiles(k: Know, isIt: (path: string) => boolean): Know;
/** Forgets what was learned from one file (after it is redacted): learned again from it as it is next time. Throws when
 *  the notes on this computer could not be written (forgotten for this session only), so that is said. */
export declare function forgetFileKnow(path: string): Promise<void>;
/** `differ`: the files say different things of it; every one is shown with its file, none picked (review 1, H1-7) */
export interface Found {
    text: string;
    cites: Src[];
    differ?: boolean;
}
/** An answer from what Ask has learned, or null. Reads only questions of a few shapes: who or what someone or something
 *  is, what a word means, a fact about someone ("Sam Lee's phone", "the father of Ophelia"), everything about a name,
 *  where else a name comes up, and what your books say about something. */
export declare function askKnow(q: string, k?: Know | null): Found | null;
