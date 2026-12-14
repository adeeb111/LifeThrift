/** Loads the table for these words' verbs (every page when none are named). A failure leaves a page empty: sentences
 *  are then read as they are said. */
export declare function loadFrames(words?: Iterable<string>): Promise<void>;
/** The table's pages for every word of these texts */
export declare function loadFramesFor(...texts: string[]): Promise<void>;
export declare const frameMisses: () => string[];
export declare const framesReady: () => boolean;
/** One sense of a verb: the situation it names, how often FrameNet saw it, and which slot says which role. */
export interface Sense {
    verb: string;
    root: string;
    total: number;
    slots: Map<string, string>;
    rank: number;
}
/** Every sense of a verb (its base form), most used first. */
export declare function sensesOf(verb: string): Sense[];
/** The sense whose slots take every part the sentence has (`used`: s, o, o2, prepositions), the most used of those. */
export declare function senseFor(verb: string, used: string[]): Sense | null;
/** A noun that names a role in a situation ("employer": the Employer in Employment), or null. */
export declare function roleNoun(noun: string): {
    root: string;
    role: string;
} | null;
/** The parts of one clause, as read: the verb's base form, and the words in each slot. */
export interface Clause {
    verb: string;
    parts: Map<string, string>;
}
/** The same clause said the one way: of the verbs that name its situation, the most common that says every role the
 *  clause has, two of them as its subject and object (kept as said when its subject would stay the same) (so "Brant works for Corvane" and "Corvane employs Brant" are both
 *  "Corvane employs Brant"; "Bo sold the bike to Ana" is "Ana bought the bike from Bo"). Null when the verb's senses
 *  don't take every part, when no verb says them all (nothing is dropped), or when it is said that way already. */
export declare function sayOneWay(c: Clause): Clause | null;
/** A verb's irregular past ("lend": "lent"), or null. */
export declare function pastOf(verb: string): string | null;
export declare function baseOfPast(form: string): string | null;
/** What usually holds after a situation (a later stage of the same scenario: hired, then employed), and which of its
 *  roles each of the situation's roles becomes there. */
export declare function afterOf(root: string): {
    root: string;
    roles: Map<string, string>;
}[];
