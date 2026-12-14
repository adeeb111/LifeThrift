import { type Script } from "./script.js";
/** Writing direction from the letters: right-to-left, left-to-right, or mixed when both are a real share. */
export declare function direction(text: string): "rtl" | "ltr" | "mixed" | "none";
type Identifier = {
    identify(text: string): {
        state: string;
        lang?: string;
        confidence: number;
    };
};
export type Run = {
    text: string;
    start: number;
    end: number;
    script: Script;
    lang?: string;
    direction: "rtl" | "ltr" | "none";
};
/** Splits text where the script changes, then names each run's language with the learned model. Adjacent runs in the
    same language are joined; punctuation and numbers stay with the run before them. Text and offsets are those of
    normalize(text). */
export declare function languageRuns(raw: string, model?: Identifier): Run[];
export type Affixes = {
    suffixes: {
        affix: string;
        stems: number;
    }[];
    prefixes: {
        affix: string;
        stems: number;
    }[];
};
/** Learns endings and beginnings: an affix counts when at least minStems different stems appear both with it and
    without it (or with another learned affix). Works on any script, since it compares letters only. */
export declare function learnAffixes(words: Iterable<string>, options?: {
    minStem?: number;
    minStems?: number;
    maxAffix?: number;
}): Affixes;
/** Splits a word into prefix, stem and suffix using learned affixes; the stem must be a known word when known is given. */
export declare function segmentWord(word: string, affixes: Affixes, known?: Set<string>): {
    prefix: string;
    stem: string;
    suffix: string;
};
export type Gloss = {
    text: string;
    concepts: string[];
};
/** Phrases of two to four words that come with a concept none of their words carry on their own, in at least
    minExamples examples. wordConcepts gives what each single word was taught to mean. */
export declare function findIdioms(glosses: readonly Gloss[], wordConcepts: ReadonlyMap<string, readonly string[]>, minExamples?: number): {
    phrase: string;
    concept: string;
    examples: number;
}[];
export {};
