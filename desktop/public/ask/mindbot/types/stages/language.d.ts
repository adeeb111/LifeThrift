import type { Stage } from '../runtime';
type Words = {
    names: Record<string, string>;
    kinds: Record<string, [string, 'm' | 'f' | 'n']>;
    ask: {
        where: string[];
        what: string[];
        capital: string[];
        in: string[];
        is: string[];
    };
    yes: string;
    no: string;
    source: string;
    inEnglish: string;
    cannot: string;
    and: string;
    but: string;
    /** greetings, and the greeting given back; a greeting of peace ("as-salamu alaykum") has its own answer */
    hello?: string[];
    helloBack?: string;
    peace?: string[];
    peaceBack?: string;
    /** the words for the four operations, and the words a sum is asked with ("cuánto", "等于") */
    ops?: Record<'+' | '-' | '*' | '/', string[]>;
    howMuch?: string[];
    /** listed words that are also everyday words ("es" is, "ou" or, "و" and): alone they never make a question or a
     *  sum asked */
    loose?: string[];
    /** where the owner stands beside the word for capital: after it ("capital de Japón") or before it ("日本的首都") */
    ofSide?: 'after' | 'before';
    /** the article a name takes ("la France", "o Brasil"), by id; a name without one takes none */
    articles?: Record<string, string>;
};
export declare function withArticles(lang: string, w: Words, sentence: string, ids: string[]): string;
export declare function frenchCountryArticle(name: string): string | undefined;
export declare function sumIn(lang: string, w: Words, text: string): string | null;
/** A greeting and the language to answer it in. A greeting more than one language uses (the peace greeting in
 *  Arabic and Urdu) is answered in the one its letters and marks show, never just the first list that has it. */
export declare function greetingIn(text: string, lists: Record<string, Words>): {
    lang: string;
    back: string;
} | null;
/** Whether the text holds the language's negation (its pack's word or words, by tense, and a second word like French
 *  pas), as a word or, in a script written without spaces, anywhere. */
export declare function negated(neg: {
    word: string | Record<string, string | undefined>;
    after?: string;
}, text: string): boolean;
export declare const stage: Stage;
export {};
