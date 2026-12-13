import { type Atom } from "./mir.js";
import type { EvidenceRef, Fact } from "./v2.js";
export type TaxonomyProof = {
    conclusion: Atom;
    steps: EvidenceRef[];
};
/** Find one bounded membership or subclass path through undisputed reports. */
export declare function taxonomyProof(question: Atom, facts: readonly Fact[]): TaxonomyProof | undefined;
export declare function verifyTaxonomyProof(proof: TaxonomyProof, facts: readonly Fact[]): boolean;
