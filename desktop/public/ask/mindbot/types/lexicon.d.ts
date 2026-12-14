/** Loads the pages of these words (and every page when none are named). A failure leaves a page empty: readers fall
 *  back to word endings. */
export declare function loadLex(words?: Iterable<string>): Promise<void>;
/** The pages of every word in these texts (a sentence, the lessons kept): what a reader of them looks up */
export declare function loadLexFor(...texts: string[]): Promise<void>;
/** Every word of these texts, as any reader may split them: whole ("warm-blooded"), and at hyphens and digits */
export declare function wordsOf(...texts: string[]): Set<string>;
export declare const lexMisses: () => string[];
/** Whether WordNet has the word as a verb, an adjective, an adverb. */
export declare const isVerbWord: (w: string) => boolean;
export declare const isAdjWord: (w: string) => boolean;
export declare const isAdvWord: (w: string) => boolean;
/** Whether any of the tables is loaded (lookups before that find nothing). */
export declare const lexReady: () => boolean;
/** the words a word is made from or makes ("congestion" <-> "congest"), never two made from the same word */
export declare const familyOf: (w: string) => string[];
/** the senses a word has (a sense is a number, the same for every word of it) */
export declare const sensesOf: (w: string) => number[];
/** Other words for a word, as file search may take them: the forms WordNet links to it ("month" and "monthly"), and
 *  the words of a sense they share when one of the two has no other sense ("power" and "electricity", "suitcase" and
 *  "bag"): a word with many senses ("run") never stands for another through one of them. */
export declare const otherWords: (w: string) => string[];
