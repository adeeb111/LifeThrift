import type { Doc } from './find';
import type { Pin } from './memory';
export type Stage = 'quoted' | 'billed' | 'reminded' | 'partly' | 'paid' | 'cancelled' | 'refunded';
export interface Step {
    stage: Stage;
    path: string;
    name: string;
    at?: number; /** how a payment was matched: the same reference number, or only the same company, currency, amount and a date soon after (a likely match, said so) */
    by?: 'id' | 'amount';
}
/** A bill's story, oldest step first; its stage now is the last step's. */
export interface Life {
    stage: Stage;
    steps: Step[];
}
export interface Graph {
    at: number;
    /** each company (as compared: "Acme Ltd" = "ACME") with its name as written and its documents */
    companies: Record<string, {
        name: string;
        docs: string[];
    }>;
    /** receipt → the bill it pays */
    pays: [string, string][];
    /** newer file → the older version it replaces */
    versions: [string, string][];
    /** each bill's story, by its path */
    life: Record<string, Life>;
    /** money documents past the limit, left out of the connections (said, never silent) */
    cut?: number;
}
/** The connections in these files, worked out now. */
export declare function buildGraph(docs: Doc[], now?: number): Graph;
export declare function saveGraph(g: Graph): Promise<boolean>;
/** Reads the kept connections into memory (once a session; Ask calls it before answering). */
export declare function loadGraph(): Promise<Graph | null>;
export declare function graph(): Graph | null;
export declare function forgetGraph(): Promise<void>;
/** Takes one file out of how your files connect (forget.ts): the companies it named, what it pays or replaces, and
 *  its steps in a bill's story. Whether anything went. */
export declare function forgetGraphFrom(path: string): Promise<boolean>;
/** A bill's stage and story, when the graph knows it. */
export declare const lifeOf: (path: string) => Life | undefined;
/** "Paid · receipt-12.pdf", "Reminded · reminder.pdf": a bill's stage now and the file that shows it. */
export declare function lifeLine(path: string): string;
/** Why a pinned answer may be out of date: a file it came from changed, was replaced by a newer version, or is gone
 *  since it was pinned. Null when it still stands (an answer you typed yourself has no files, and always stands). */
export declare function staleWhy(p: Pin, docs: Doc[], g?: Graph | null): {
    why: 'changed' | 'replaced' | 'gone';
    name: string;
} | null;
