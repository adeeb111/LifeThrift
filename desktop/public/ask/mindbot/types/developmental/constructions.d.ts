import type { Atom, Fact, EvidenceRef } from "./v2.js";
type Construction = {
    template: string;
    relation: string;
    evidence: EvidenceRef[];
};
export declare function learnConstructions(facts: readonly Fact[], scope: string): Construction[];
export declare function renderQuestion(template: string, meaning: Atom): string;
export declare function matchConstruction(template: string, words: string[], relation: string): Atom[];
export {};
