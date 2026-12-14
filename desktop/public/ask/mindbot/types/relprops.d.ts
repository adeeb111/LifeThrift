export type Kind = 'both' | 'inverse' | 'passes';
/** A relation's key: a verb's ("trust", "can reach") or "be:" and the words before its other thing ("be:married to",
 *  "be:parent of"). `rel` may stop short of the last word ("be:married"): it then names every "be:married …". */
export interface RelProp {
    rel: string;
    p: Kind;
    other?: string; /** taught as not so ("trust does not pass on") */
    no?: boolean;
}
/** A "be" relation's words, split into its key and its other thing: "married to vera" -> ["be:married to", "vera"];
 *  "the parent of jon" -> ["be:parent of", "jon"]; null when the words are no relation between two things. */
export declare function beRel(o: string): {
    rel: string;
    phrase: string;
    other: string;
} | null;
/** Whether a relation key is one a property names (its own, or "be:married" for "be:married to") */
export declare const names: (prop: string, rel: string) => boolean;
/** What English says of a relation without teaching: both ways, or its inverse. */
export declare function builtIn(rel: string): RelProp | null;
/** Reads a sentence that says what a relation is like, or null. `read` is lessons.ts's reader of one plain claim,
 *  giving the relation key and its two things (keys) of "Xandor trusts Yelmira". `word` gives the relation keys a
 *  word names ("trust" -> ["trust"], "admiring" -> ["admire"], "being married" -> ["be:married"]). */
export declare function readProp(t: string, read: (claim: string) => {
    rel: string;
    s: string;
    o: string;
} | null, word: (w: string) => string[]): RelProp[] | null;
