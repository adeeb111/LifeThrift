/** Words for kinds of file, as people say them (the kinds a flow can read: bricks/kinds.ts). */
export declare const KIND_WORDS: Record<string, 'pdf' | 'image' | 'word' | 'sheet' | 'slides' | 'text' | 'html'>;
/** Each brick and the phrases that ask for it (all in plain form). A phrase of several words matches when its words
 *  come in that order, with at most one other word between them ("make them searchable", "number the pages"). */
export declare const BRICK_PHRASES: [string, string[]][];
/** What Combine into makes, by the words for it. */
export declare const TARGET_WORDS: [string, string[]][];
/** Stamp words known by name, so a misspelling of one is read as it ("aproved"). Any other word said after "stamp" or
 *  "mark as" is stamped as said (understand.ts), so this list stays short: each word here is one more that others are
 *  corrected to. */
export declare const STAMPS: string[];
/** Words that are never "corrected", though a known word is a letter or two away ("switch" is not "stitch", "clear"
 *  is not "clean", "selected" is not "rejected"). Add a word here when the corrector gets one wrong. */
export declare const NEVER_FIX: Set<string>;
export declare const isGlue: (w: string) => boolean;
/** Every word the agent knows, for correcting a misspelled one to. */
export declare const VOCAB: Set<string>;
/** Plain form of a word: lower case, accents off, a plural or verb ending taken off when the rest is a known word. */
export declare function plain(w: string): string;
/** Edits between two words (a letter added, dropped, changed, or two swapped). */
export declare function distance(a: string, b: string): number;
export interface Token {
    said: string;
    word: string;
    fixed: boolean;
}
/** A request as words, each corrected to the closest known word when it is not one (and close enough). */
export declare function tokens(text: string): Token[];
/** Where a phrase is said: the index of its first word, or -1. Its words in order, with at most one word between. */
export declare function findPhrase(ws: string[], phrase: string): number;
/** Words that ask for something to be done, when the app gives none of its own (Host.doingWords): the common ones,
 *  for an app that runs checks or changes its settings, and PDFBrick's file verbs. */
export declare const DOING_WORDS: string[];
/** The doing words as one pattern, whole words only, any case. */
export declare const doingPattern: (words: readonly string[]) => RegExp;
export declare const DOING_VERBS: RegExp;
