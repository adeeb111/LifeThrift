import type { Consolidated, LangMeaning, LanguageObservation } from "./language.js";
export type SentenceCheck = {
    ok: true;
} | {
    ok: false;
    problems: string[];
};
export declare class MeaningChecker {
    private readonly utterances;
    private readonly glosses;
    private readonly memo;
    constructor(observations: readonly LanguageObservation[], consolidated?: readonly Consolidated[]);
    /** Read a sentence in a pack language with the pack's clause reader and raw word evidence only. Returns nothing
     *  unless every word has exactly one evidenced concept. */
    readWithPack(lang: string, text: string): LangMeaning | undefined;
    /** One form for a word: with a grammar pack, its first lemma ("eats" and "ate" become "eat"). */
    private norm;
    private readonly links;
    /** Word-to-concept links from taught sentences alone. A word and a concept are linked when the word is in every
     *  sentence that holds the concept and the concept in every sentence that holds the word, and one of the two is
     *  then the only candidate left. Linked pairs are taken out and the rest are tried again. A single sentence
     *  links nothing, because every word in it fits every concept. */
    private linksOf;
    /** The concepts that raw evidence ties to a word: a gloss, a consolidated lexeme, a pack pronoun or a link from
     *  taught sentences. */
    conceptsFor(lang: string, key: string): Set<string>;
    private conceptsOf;
    /** Words that appeared only in taught sentences with a feature, never in ones without it. */
    private markers;
    check(lang: string, text: string, intended: LangMeaning): SentenceCheck;
    private checkWithPack;
    private checkFromEvidence;
}
