import type { Atom } from "./mir.js";
export type Rule = {
    id: string;
    if: Atom[];
    then: Atom;
    /** Exceptions: the rule does not apply when any of these holds for the same bindings. */
    unless?: Atom[];
};
export type Proof = {
    fact: Atom;
    rule?: string;
    from: Proof[];
    given?: true;
};
/** Forward chaining with exceptions. Returns every derived fact with its proof. A fact is never used to prove
 *  itself, so circular rules derive nothing new. Exceptions are checked against what is known at the end
 *  (defeasible: a later fact can block an earlier conclusion, and the conclusion is then withdrawn, with anything
 *  built on it). A withdrawn conclusion that another rule, or the same rule from other facts, still reaches is kept. */
export declare function deduce(facts: Atom[], rules: Rule[]): {
    proofs: Map<string, Proof>;
    blocked: {
        fact: Atom;
        rule: string;
        because: Atom;
    }[];
    complete: boolean;
};
/** True when a proof uses its own conclusion somewhere below it. deduce never builds one; this checks proofs that
 *  come from elsewhere (a teacher, an imported package). */
export declare function isCircular(proof: Proof): boolean;
/** Induction: from examples of a single-variable property, propose "if A(x) then B(x)" for each pair of observed
 *  relations, keeping only rules that every positive case supports and listing exceptions. A rule with fewer than
 *  minSupport cases, or more exceptions than maxExceptionShare allows, is rejected as an overgeneralization. */
export declare function induce(examples: {
    entity: string;
    properties: string[];
}[], options?: {
    minSupport?: number;
    maxExceptionShare?: number;
}): {
    if: string;
    then: string;
    support: number;
    exceptions: string[];
    state: "candidate" | "rejected";
    reason?: string;
}[];
/** Abduction: explanations for an observation, as sets of assumptions that would let a rule conclude it.
 *  Explanations with fewer assumptions come first. They are hypotheses, never facts. */
export declare function abduce(observation: Atom, facts: Atom[], rules: Rule[]): {
    rule: string;
    assume: Atom[];
    known: Atom[];
    state: "hypothesis";
}[];
/** Analogy by structure: find the entity mapping from a source domain to a target that preserves the most
 *  relations, then carry over the source relations the target lacks as candidates. */
export declare function analogy(source: Atom[], target: Atom[], options?: {
    maxEntities?: number;
}): {
    mapping: Record<string, string>;
    shared: number;
    candidates: {
        fact: {
            relation: string;
            args: string[];
        };
        state: "candidate";
    }[];
};
/** Counterfactual: what would follow if some facts were added or removed. Memory is not touched. */
export declare function counterfactual(facts: Atom[], rules: Rule[], change: {
    add?: Atom[];
    remove?: Atom[];
}, question: Atom): {
    actual: boolean;
    supposed: boolean;
    changes: boolean;
    state: "hypothetical";
};
/** Whether a condition is necessary, sufficient, both or neither for an outcome, judged from observed cases.
 *  With no counterexample but fewer than minCases cases, the answer is "untested". */
export declare function conditionKind(cases: {
    condition: boolean;
    outcome: boolean;
}[], minCases?: number): {
    kind: string;
    cases: number;
};
/** Part-whole: everything a thing is part of, through any number of steps, with no cycles. */
export declare function partOf(parts: [part: string, whole: string][], thing: string): string[];
/** Similarity of two things by shared properties (Jaccard), and the differences both ways. */
export declare function compare(a: string[], b: string[]): {
    similarity: number;
    shared: string[];
    onlyFirst: string[];
    onlySecond: string[];
};
/** Classification by nearest prototype; abstains when two classes tie or nothing is shared. */
export declare function classify(properties: string[], prototypes: Record<string, string[]>): {
    state: "abstain";
    scored: {
        name: string;
        score: number;
    }[];
    class?: undefined;
} | {
    state: "classified";
    class: string;
    scored: {
        name: string;
        score: number;
    }[];
};
/** Causation versus correlation. Things that only happened together are a correlation. A cause needs an
 *  intervention (the cause was changed on purpose and the effect followed) or, failing that, the cause always came
 *  first and no other recorded factor was present every time. */
export declare function causalStatus(records: {
    cause: boolean;
    effect: boolean;
    intervened?: boolean;
    causeTime?: number;
    effectTime?: number;
    others?: string[];
}[]): {
    status: "no-association";
    together: number;
    basis?: undefined;
} | {
    status: "causal";
    together: number;
    basis: string;
} | {
    status: "candidate-cause";
    together: number;
    basis: string;
} | {
    basis?: undefined;
    status: "correlation";
    together: number;
    possibleConfounders?: string[] | undefined;
};
/** A statement's footing: observed (seen in a source), inferred (derived by a rule) or assumed (supposed without
 *  evidence). Only observed and inferred statements may be used as premises for answers. */
export type Footing = "observed" | "inferred" | "assumed";
export declare const usableAsPremise: (f: Footing) => f is "inferred" | "observed";
/** Allen's interval relations between two closed intervals. */
export declare function intervalRelation(a: {
    start: number;
    end: number;
}, b: {
    start: number;
    end: number;
}): "after" | "before" | "contains" | "during" | "equals" | "finished-by" | "finishes" | "meets" | "met-by" | "overlapped-by" | "overlaps" | "started-by" | "starts";
/** Whether an event's time is past, present or future relative to now. */
export declare function tenseOf(event: {
    start: number;
    end: number;
}, now: number): "past" | "present" | "future";
/** Bayes' rule for one piece of evidence. */
export declare function bayes(prior: number, likelihoodIfTrue: number, likelihoodIfFalse: number): number;
/** Combine reports for a claim. Reports that share an origin count once (repeating a source adds nothing), and
 *  each independent origin updates the belief by its reliability. */
export declare function combineReports(prior: number, reports: {
    origin: string;
    supports: boolean;
    reliability: number;
}[]): {
    probability: number;
    independent: number;
    ignoredRepeats: number;
};
