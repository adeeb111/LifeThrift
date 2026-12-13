import type { EvidenceRef, Fact } from "./v2.js";
import type { Meaning, Proposition } from "./mir.js";
type Record = EvidenceRef & {
    meaning: Meaning;
};
type Statement = Extract<Proposition, {
    kind: "statement";
}>;
export declare function inferMeaning(question: Statement, records: readonly Record[], facts: readonly Fact[]): {
    kind: "candidate";
    witnesses: EvidenceRef[];
    assumed?: Proposition[] | undefined;
} | null;
export {};
