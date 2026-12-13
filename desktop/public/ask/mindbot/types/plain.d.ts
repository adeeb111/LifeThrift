interface Words {
    freq: string;
    common: string[];
    core: string[];
    common_names: string[];
    chat: Record<string, string>;
    typed_contractions: Record<string, string>;
    contractions: Record<string, string>;
    misspellings: Record<string, string>;
    urgent_misspellings: Record<string, string>;
    joined_words: Record<string, string>;
    laughter: string[];
    us_spellings: Record<string, string>;
    doubled_not_a_slip: string[];
    real_words: string[];
}
/** The word tables, read once (about 300 KB, loaded only when Ask first reads a message). */
export declare function loadPlain(): Promise<void>;
/** Builds the tables from the word lists (tests pass them in directly). */
export declare function usePlainWords(w: Words): void;
/** Words your files use ("Topogram", "SAR-Hmc", a company's name): never "fixed". */
export declare function keepWords(words: Iterable<string>): void;
/** keepWords for a word source that does not change (the vocabulary): its words are kept once for each loading of the
 *  tables, not on every turn. */
export declare function keepWordsOf(from: object, words: () => Iterable<string>): void;
export interface Plain {
    text: string;
    changes: [string, string][];
}
/** The message in plain words; what changed, word by word. Before the tables are loaded, the message as typed. */
export declare function plain(text: string): Plain;
/** The real question inside a long, rambling message ("so yeah I was thinking… anyway how do I make my laptop
 *  faster"): its last part that is asked, when the rest is chatter. null when the message is short, is one question, or
 *  says something before it that is not chatter (a lesson, a fact: those are read whole). */
export declare function askedIn(text: string): string | null;
/** How common a word is in everyday English (0 is the most common), or undefined when it isn't among the frequent
 *  words or the tables aren't loaded. Lets a module that knows one subject's sense of a word ("terminal", "driver")
 *  tell when the word also has an everyday sense. */
export declare const rankOf: (word: string) => number | undefined;
export {};
