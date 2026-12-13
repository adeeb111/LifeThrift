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
    /** the article a name takes ("la France", "o Brasil"), by id; a name without one takes none */
    articles?: Record<string, string>;
};
export declare function withArticles(lang: string, w: Words, sentence: string, ids: string[]): string;
/** "¿Cuánto es 2 más 3?", "7 fois 6", "5加3等于几": a sum in the language's own words for the operations, as digits and
 *  signs ("2+3"), or null. Every other word must be one a sum is asked with, so a sentence with numbers in it is not
 *  read as a sum. */
export declare function sumIn(lang: string, w: Words, text: string): string | null;
export declare const stage: Stage;
export {};
