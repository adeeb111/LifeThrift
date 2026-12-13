/** Loads the word tables once (about 380 KB; a failure leaves them empty: readers fall back to word endings). */
export declare function loadLex(): Promise<void>;
/** Whether WordNet has the word as a verb, an adjective, an adverb. */
export declare const isVerbWord: (w: string) => boolean;
export declare const isAdjWord: (w: string) => boolean;
export declare const isAdvWord: (w: string) => boolean;
/** Whether the tables are loaded (lookups before that find nothing). */
export declare const lexReady: () => boolean;
export declare function familyOf(w: string): string[];
/** the senses a word has (a sense is the start of its line in the table) */
export declare function sensesOf(w: string): number[];
/** Other words for a word, as file search may take them: the forms WordNet links to it ("month" and "monthly"), and
 *  the words of a sense they share when one of the two has no other sense ("power" and "electricity", "suitcase" and
 *  "bag"): a word with many senses ("run") never stands for another through one of them. */
export declare function otherWords(w: string): string[];
