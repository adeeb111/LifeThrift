import { type Atom } from "./mir.js";
import type { EvidenceRef, Fact } from "./v2.js";
export declare function learnProcedure(facts: readonly Fact[], scope: string, initial: Atom[], goal: Atom): {
    entity: string;
    scope: string;
    premise: EvidenceRef;
    steps: {
        before: string;
        after: string;
        action: string;
        evidence: EvidenceRef[];
    }[];
} | null;
