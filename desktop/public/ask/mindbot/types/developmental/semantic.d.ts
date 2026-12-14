import type { Meaning } from "./mir.js";
export type Entity = {
    id: string;
    label: string;
    kind: "individual" | "class" | "unknown";
};
export type Proposition = {
    subject: string;
    predicate: string;
    object: string;
    polarity: "positive" | "negative";
    modality: "asserted" | "possible" | "hypothetical" | "unknown";
    scope: string;
    time: string;
};
export type Source = {
    id: string;
    revision: string;
    span: string;
};
export type Claim = {
    id: string;
    meaning: Proposition;
    source: Source;
    parents: string[];
    state: "reported" | "candidate";
};
export declare class SemanticMemory {
    private entities;
    private claims;
    register(e: Entity): void;
    resolve(label: string): Entity[];
    add(c: Claim): void;
    exportSource(source: string, revision: string): {
        id: string;
        meaning: Meaning;
        span: string;
    }[];
    invalidate(source: string, revision: string): string[];
    inspect(q: Omit<Proposition, "polarity">): {
        state: string;
        claims: Claim[];
        candidates: Claim[];
    };
}
