/** Scripts classified by Unicode property. Anything else is reported as "Other". */
export declare const SCRIPTS: readonly ["Latin", "Cyrillic", "Greek", "Armenian", "Georgian", "Hebrew", "Arabic", "Syriac", "Thaana", "Devanagari", "Bengali", "Gurmukhi", "Gujarati", "Oriya", "Tamil", "Telugu", "Kannada", "Malayalam", "Sinhala", "Thai", "Lao", "Tibetan", "Myanmar", "Khmer", "Ethiopic", "Hangul", "Hiragana", "Katakana", "Han", "Mongolian", "Cherokee", "Canadian_Aboriginal"];
export type Script = typeof SCRIPTS[number] | "Other";
export declare function scriptOf(char: string): Script | "Common";
/** NFC, control characters removed, whitespace collapsed. Invisible marks that change no word (zero-width space,
 *  soft hyphen, the bidi embeddings, overrides, isolates and direction marks) are removed too, so a word hidden in them
 *  reads as itself. Joiners (ZWJ, ZWNJ) are kept: they change meaning in several scripts. */
export declare function normalize(text: string): string;
/** The form used to compare words: compatibility-normalized and case-folded the same on every machine (no locale):
 *  full folding for the letters whose lowercase alone doesn't meet (German \u00DF and SS, Turkish \u0130 and \u0131
 *  with i), so they match. */
export declare const foldKey: (word: string) => string;
/** Share of letters in each script, largest first. */
export declare function detectScripts(text: string): {
    script: Script;
    share: number;
}[];
export type Token = {
    text: string;
    key: string;
    script: Script;
    start: number;
    end: number;
    segmentation: "space" | "dictionary" | "character";
};
/** Words with their script. Spaced scripts split on letters, numbers and combining marks (so Indic vowel signs and
 *  viramas stay inside the word). Unspaced scripts use the platform's word segmenter when it has one; without one,
 *  Han and kana fall back to single characters and other unspaced runs stay whole. */
export declare function tokenize(text: string, maxTokens?: number): Token[];
/** Whether a script is normally written with spaces between words, which decides how a sentence is joined back. */
export declare const spaced: (script: Script) => boolean;
/** Sentences, split on the full stops and question marks of several scripts. */
export declare function sentences(text: string, max?: number): string[];
