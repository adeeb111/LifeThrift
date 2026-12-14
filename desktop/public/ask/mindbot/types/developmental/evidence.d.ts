import type { Atom, Meaning, Proposition } from "./mir.js";
import type { Fact } from "./v2.js";
export declare function atomContent(atom: Atom): Proposition;
export declare function factMeaning(fact: Fact): Meaning;
/** One key per meaning. Numbers JSON can't hold (NaN, the infinities, -0) keep their own spelling instead of
 *  becoming null or 0; roles sort by name and then by content, so two roles of one name give one key in any order.
 *  A field that is undefined is the same as one that is absent. */
export declare function meaningKey(proposition: Proposition): string;
