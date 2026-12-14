import { monthWord } from './when';
import type { Item } from './contracts';
import { type Truth } from './rules';
import { type Rule as GenericRule } from './developmental/reasoning';
import { type Background } from './general';
import type { Atom } from './developmental/mir';
/** An answer reasoned from what you said, or null when the question isn't one it can reason about. */
export declare function reasonOf(text: string): {
    text: string;
    using: Item[];
    truth?: Truth;
} | null;
/** A rule the Cognitive Compiler found in the packages and verified (compiler.ts verifyRules, src/verified-rules.json):
 *  the clause over $0..$7, and how it held up. */
export interface CompiledRule {
    rule: {
        premises: Atom[];
        conclusion: Atom;
        exceptions: Atom[];
    };
    support: number;
    counter: number;
    heldOut: {
        right: number;
        wrong: number;
        precision: number | null;
    };
    generalization: {
        right: number;
        wrong: number;
        precision: number | null;
    };
    used?: boolean;
}
/** A compiled rule in words: "if a is part of b, and b is part of c, then a is part of c". */
export declare function ruleText(r: {
    premises: Atom[];
    conclusion: Atom;
}): string;
/** Only rules that are used (they held out and generalized), that the hand rules don't already give, as rules for
 *  deduce, with their words. */
export declare function usable(rules: readonly CompiledRule[]): {
    rule: GenericRule;
    text: string;
}[];
/** Whether the general rules could read this as a question at all (cheap; the reason stage asks before it loads
 *  MindBot's built-in knowledge, so a turn that is no such question costs nothing). */
export declare const genericAsks: (text: string) => boolean;
/** An answer worked out with the general rules from what you said and, when given, MindBot's own knowledge
 *  (general.ts background). Only a conclusion that takes at least one rule is given: a fact said or known as it is
 *  is answered elsewhere. Null when the facts don't prove it (never a "no" from silence). Bounded: the facts are only
 *  those reached from what was asked about, and the proof search has its own step budget. */
export declare function reasonGeneric(text: string, known?: Background, compiled?: readonly {
    rule: GenericRule;
    text: string;
}[]): {
    text: string;
    using: Item[];
    truth: Truth;
    sources?: string[];
    rules?: string[];
} | null;
export declare function counterOf(text: string, known: Background, disjoint?: readonly (readonly [string, string])[]): {
    text: string;
    using: Item[];
    truth: Truth;
    sources: string[];
    rules: string[];
} | null;
/** "I had 5 apples and ate 2, how many are left?", "if I have 10 dollars and spend 4, how much is left?",
 *  "I have 3 books and buy 2 more, how many do I have?": one taking away or adding, worked out and shown. */
export declare function wordProblem(text: string): string | null;
export declare const HOLIDAY: Record<string, [number, number]>;
export declare const MONTHS: string[];
export { monthWord };
/** "how many days until christmas", "how long till Dec 25", "days until March 3": counted from today. */
export declare function daysUntil(text: string, now: Date): string | null;
