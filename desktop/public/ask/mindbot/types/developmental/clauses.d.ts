import { type Atom } from "./mir.js";
import type { EvidenceRef, Fact } from "./v2.js";
export type Clause = {
    premises: Atom[];
    conclusion: Atom;
    exceptions: Atom[];
};
export declare function validateClause(rule: Clause): void;
export declare function deriveClause(rule: Clause, goal: Atom, facts: readonly Fact[], budget?: number): EvidenceRef[] | null;
export type ClauseExample = {
    premises: Atom[];
    conclusion: Atom;
    positive: boolean;
};
export declare function induceClause(examples: ClauseExample[]): Clause | null;
