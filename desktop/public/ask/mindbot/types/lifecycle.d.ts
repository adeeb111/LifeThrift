export type SourceState = 'live' | 'forgotten';
export interface SourceStatus {
    path: string;
    state: SourceState;
    /** the content hash it was learned (or forgotten) at */
    hash?: string;
    /** when a cap cut it: how much was read, of how much, in characters (or bytes for a file too big to open) */
    read?: {
        n: number;
        m: number;
        unit: 'characters' | 'bytes';
    };
    /** stores a forget has not yet reached; retried each turn */
    pending?: string[];
    at: number;
}
/** What admitting a document found: new, unchanged, changed (what was learned from the old version must go), or
 *  refused (forgotten, under a forgotten folder, or a forget still under way). */
export type Admit = 'new' | 'same' | 'changed' | 'refused';
/** Where the ledger is kept, under the namespace (ledger.ts, loaded when first needed). */
export declare const LEDGER_KEY = "life.sources";
/** A document's content hash: two FNV-1a passes over its text, 16 hex digits. Cheap, and changes with any edit. */
export declare function hashText(units: readonly {
    text: string;
}[] | string): string;
/** A document's version, by its content (review 1, H1-4/H1-16): what every store compares to tell an edit. A date or
 *  a length that stays the same never hides an edit, and a date that changes with the same text is not one. */
export declare function docVersion(d: {
    rev?: string;
    modified?: number;
    units: readonly {
        text: string;
    }[];
}): string;
/** A source's identity (review 1, H1-14): a Windows path ("C:\\Docs\\a.txt", or any with a backslash) is the same file
 *  in any case and with either separator; any other path is itself (on Linux, A.txt and a.txt are two files). */
export declare function sourceKey(path: string): string;
/** Whether a path is the folder or under it ('/' or '\' after it). */
export declare function under(path: string, folder: string): boolean;
/** A stage read only part of a document (a size, time or memory cap): `n` of `m` characters. */
export declare function noteCut(path: string, n: number, m: number): void;
/** The cuts noted since the last call in a namespace (the current one unless named), and forgets them. */
export declare function takeCuts(name?: string): [string, number, number][];
/** "I read only the first 262,144 of 400,000 characters of big.txt." for a cut source, or ''. */
export declare function cutLine(s: SourceStatus | undefined, name: string): string;
