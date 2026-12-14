import type { EvidenceRef, Fact } from "./v2.js";
import type { Meaning, Proposition } from "./mir.js";
type Record = EvidenceRef & {
    meaning: Meaning;
};
type Statement = Extract<Proposition, {
    kind: "statement";
}>;
/** A candidate for a reported positive statement no source states, from a stated law ("all C are ...", "if P then
 *  Q unless E"). It is meant for a question the evidence leaves unknown (v2 asks it only then): what is stated
 *  directly, or denied, is answered from the evidence, not here. Laws whose conclusion could match come first, up to
 *  256. A premise variable the conclusion does not bind is searched for among the stated facts ("if x owns some y"). */
export declare function inferMeaning(question: Statement, records: readonly Record[], facts: readonly Fact[]): {
    kind: "candidate";
    witnesses: EvidenceRef[];
    assumed?: Proposition[] | undefined;
} | null;
export {};
