/** term → [plain meaning, other names people use]. One or two sentences each. */
export declare const TERMS: Record<string, [string, string[]]>;
export declare const TERM_CLASHES: string[];
/** The term a word or phrase names, or null. */
export declare const termOf: (w: string) => string | null;
interface Topic {
    re: RegExp;
    note: string;
    text: string;
}
/** Questions people ask about getting, checking and moving files, each with its answer. First match wins, so the
 *  narrower questions come first. */
export declare const TOPICS: Topic[];
/** What a transfer question means, answered from the words and topics above; null when it is not one. */
export declare function transferAnswer(text: string, note?: (s: string) => void): string | null;
export {};
