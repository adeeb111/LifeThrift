import { type Clause } from "./clauses.js";
import type { Atom } from "./mir.js";
export type CompileFact = {
    atom: Atom;
    negative?: boolean;
};
export type CompiledRule = {
    rule: Clause;
    shape: "same" | "inverse" | "chain" | "property";
    support: number;
    counter: number;
    unknown: number;
    /** Counterexamples explained by the exception. */
    excused: number;
};
export type CompileOptions = {
    minSupport?: number;
    maxCounterShare?: number;
    maxRules?: number;
    maxWork?: number;
};
declare class Index {
    readonly pos: Set<string>;
    readonly neg: Set<string>;
    readonly binary: Map<string, [string, string][]>;
    readonly unary: Map<string, Set<string>>;
    constructor(facts: readonly CompileFact[]);
    private sorted?;
    unarySorted(): [string, Set<string>][];
    state(relation: string, args: readonly string[]): "no" | "unknown" | "yes";
}
export declare function compileRules(facts: readonly CompileFact[], options?: CompileOptions): CompiledRule[];
/** Applies a rule to facts and returns the new conclusions it draws (one step, exceptions respected). */
export declare function applyRule(rule: Clause, facts: readonly CompileFact[]): Atom[];
/** How a rule does on facts it was not compiled from: how many of its conclusions they confirm or deny. */
export declare function checkRule(rule: Clause, known: readonly CompileFact[], heldOut: readonly CompileFact[]): {
    right: number;
    wrong: number;
    open: number;
    precision: number | null;
};
export type RuleSchema = {
    functional?: readonly string[];
    disjoint?: readonly (readonly [string, string])[];
    complete?: readonly string[];
};
/** What is safe to close in MindBot's education packages: only definitions and fixed lists. Pairs that depend on a
 *  convention or a simplification (herbivore/carnivore, insulator/conductor, the primary colours of paint) are left
 *  open, so a rule is never denied by them. */
export declare const EDUCATION_SCHEMA: RuleSchema;
type State = "yes" | "no" | "unknown";
/** Facts read under the closed-world assumptions of a schema: yes, no (with why) or unknown. */
export declare class ClosedWorld {
    readonly index: Index;
    private readonly functional;
    private readonly disjoint;
    private readonly complete;
    private readonly classes;
    private readonly kinds;
    /** `basis`: the facts the closed-world guesses (classes, kinds) are drawn from, when they must not see all of
     *  `facts` (held-out checking: the held-out facts confirm or deny, but must not shape what is assumed). */
    constructor(facts: readonly CompileFact[], schema?: RuleSchema, minKind?: number, basis?: readonly CompileFact[]);
    private memberNo;
    /** The state of an atom, and why it is no when it is. */
    judge(a: Atom): {
        state: State;
        why?: string;
    };
}
export type DomainFact = CompileFact & {
    domain?: string;
};
export type VerifyOptions = CompileOptions & {
    schema?: RuleSchema;
    /** Held-out folds (default 3). */
    folds?: number;
    /** Least share of judged conclusions that must hold, held out and on other domains (default 0.9). */
    minPrecision?: number;
    /** Least number of held-out (and other-domain) conclusions that must be confirmed (default 2). */
    minHeldOut?: number;
};
export type VerifiedRule = CompiledRule & {
    /** premises and conclusion, without exceptions */
    id: string;
    /** Conclusions the closed world denies, with why (first few), and how many there are. */
    counterexamples: {
        atom: Atom;
        why: string;
    }[];
    closedCounter: number;
    heldOut: {
        right: number;
        wrong: number;
        folds: number;
        precision: number | null;
    };
    generalization: {
        right: number;
        wrong: number;
        precision: number | null;
        learnedOn: string[];
        testedOn: string[];
    };
    kept: boolean;
    used: boolean;
    why: string;
};
/** Finds rules (compileRules) and keeps only those that hold up: closed-world counterexamples, held-out checking and
 *  generalization to unseen domains, as described above. Every rule found is returned, kept or not, with why. */
export declare function verifyRules(facts: readonly DomainFact[], options?: VerifyOptions): VerifiedRule[];
export {};
