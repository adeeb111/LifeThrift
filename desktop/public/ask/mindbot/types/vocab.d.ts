export interface Vocab {
    acronyms: Record<string, string>;
    near: Record<string, [string, number][]>;
    files: number;
    at: number;
    /** Which documents taught each word (lifecycle): `src` lists the documents' paths; `acr` and `near` give, per word,
     *  their indexes in base 36 joined by '.', or '*' for a word more than 16 documents taught (one document forgotten
     *  never takes it). Without it (learned by an older version) a word can't be traced to a document. */
    from?: {
        src: string[];
        acr: Record<string, string>;
        near: Record<string, string>;
    };
}
/** What has been learned so far. */
export declare const vocab: () => Vocab;
/** Puts back what was learned before (from storage), or sets it (tests). */
export declare const useVocab: (v: Vocab) => void;
/** Reads what was learned into memory (once a session; the warm-up after indexing and Ask call it). */
export declare const loadVocab: () => Promise<void>;
/** Forgets every word meaning learned from your files ("forget my files", forget.ts). It is learned across all files
 *  together, so one document can't be taken out of it on its own. */
export declare const forgetVocab: () => Promise<void>;
/** Keeps what was learned (vocab-from.ts, after taking a document out). */
export declare const keepVocab: (v: Vocab) => void;
/** Learns from the files' text, a little at a time (`pause` gives way to you between steps). */
export declare function learnVocab(docs: {
    path?: string;
    units: {
        text: string;
    }[];
}[], pause?: () => Promise<unknown>): Promise<Vocab>;
/** The acronyms of a question spelled out, as your files spell them: "PO total" also searches "purchase order". */
export declare function spelledFromFiles(text: string): string;
/** Words related to a search word in your files, each with how much it counts (0.5 for the strongest). */
export declare function related(stem: string): [string, number][];
