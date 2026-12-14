import type { Fact, EvidenceRef } from "./v2.js";
export declare function resolveIdentity(facts: readonly Fact[], scope: string, label: string): {
    state: string;
    groups: {
        entities: string[];
        evidence: EvidenceRef[];
    }[];
    excluded: string[];
};
