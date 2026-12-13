import type { Atom, Meaning, Proposition } from "./mir.js";
import type { Fact } from "./v2.js";
export declare function atomContent(atom: Atom): Proposition;
export declare function factMeaning(fact: Fact): Meaning;
export declare function meaningKey(proposition: Proposition): string;
