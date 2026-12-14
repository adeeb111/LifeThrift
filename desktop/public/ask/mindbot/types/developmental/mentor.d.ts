import type { Atom } from "./mir.js";
export type Claim = {
    atom: Atom;
    negative: boolean;
};
export type Teacher = {
    id: string;
    location: "local" | "remote";
    costPerQuestion: number;
    /** who stands behind it (an endpoint, a model): teachers with the same provider agree as one */
    provider?: string;
    ask: (question: Atom, signal: AbortSignal) => Promise<Claim[]>;
};
export type DeskPolicy = {
    localOnly: boolean;
    maxCost: number;
    agreement: number;
    timeoutMs: number;
};
export type Verdict = {
    claim: Claim;
    status: "accepted" | "rejected" | "pending";
    teachers: string[];
    why: string;
};
type Known = (atom: Atom) => "positive-support" | "negative-support" | "unknown" | string;
export declare class MentorDesk {
    private teachers;
    private spent;
    private ledger;
    private readonly policy;
    constructor(policy: DeskPolicy);
    add(teacher: Teacher): void;
    costs(): {
        spent: number;
        remaining: number;
        ledger: {
            teacher: string;
            cost: number;
            question: string;
            ok: boolean;
        }[];
    };
    /** Asks the teachers that the budget allows, checks every answer, and says which claims were accepted. The budget
     *  is reserved cheapest first, then the chosen teachers are asked together, so the whole consult takes at most one
     *  timeout, not one per teacher. A `known` that throws leaves a claim pending, never accepted. */
    consult(question: Atom, known: Known, signal?: AbortSignal): Promise<Verdict[]>;
}
type Row = {
    atom: Atom;
    negative?: boolean;
};
/** What a set of package facts says about a claim: the same fact, the same fact denied, another answer to a
 *  one-answer relation, or nothing. */
export declare function factsSay(facts: readonly Row[], claim: Claim): "agree" | "deny" | "unknown";
/** A local teacher made of education package facts (the chunks the curriculum has studied). It answers with the
 *  package's own fact when it has one, its denial when it denies it, and nothing when it does not know: it never
 *  guesses. Free and on this device. */
export declare function educationTeacher(facts: () => Promise<readonly Row[]>): Teacher;
export {};
