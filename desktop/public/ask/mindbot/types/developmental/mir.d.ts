export type EntityReference = {
    kind: "entity" | "class";
    id: string;
}
/** A name not yet resolved; `id` is the exporter's own handle for it, so a re-import can link it again. */
 | {
    kind: "unresolved";
    label: string;
    id?: string;
} | {
    kind: "variable";
    name: string;
};
export type Value = EntityReference | {
    kind: "quantity";
    value: number;
    unit: string;
} | {
    kind: "interval";
    start: number;
    end: number;
} | Proposition;
export type Proposition = {
    kind: "relation" | "event" | "action";
    name: string;
    roles: {
        name: string;
        value: Value;
    }[];
} | {
    kind: "conditional";
    premise: Proposition;
    conclusion: Proposition;
    unless?: Proposition[];
}
/** Someone's belief, knowledge, intention, wish or doubt about a proposition. The content is not asserted. */
 | {
    kind: "attitude";
    attitude: "believes" | "knows" | "intends" | "wants" | "doubts";
    holder: EntityReference;
    content: Proposition;
} | {
    kind: "quantified";
    quantifier: "all" | "some";
    variable: string;
    domain: EntityReference;
    body: Proposition;
} | {
    kind: "statement";
    polarity: "positive" | "negative";
    modality: "asserted" | "reported" | "possible" | "hypothetical" | "unknown";
    scope: string;
    content: Proposition;
    time?: TimeRef;
};
/** When a statement holds: a tense relative to when it was said, or an interval in seconds since the epoch. */
export type TimeRef = {
    kind: "tense";
    tense: "past" | "present" | "future";
} | {
    kind: "interval";
    start: number;
    end: number;
};
export type Meaning = {
    version: 1;
    proposition: Proposition;
};
export declare const identifier: (value: unknown) => value is string;
export declare function fields(value: unknown, ...keys: string[]): value is Record<string, unknown>;
export declare function list(value: unknown, max: number): value is unknown[];
/** Whether a meaning is well formed. Valid is not true: a statement's modality (possible, hypothetical), an
 *  attitude's content (even "knows") and a quantified body are not asserted by being valid; only a statement with
 *  modality "asserted" or "reported" claims anything, and then only as its source's claim. */
export declare function validateMeaning(input: unknown): input is Meaning;
export type Atom = {
    relation: string;
    args: string[];
};
export declare function validateAtom(value: unknown): asserts value is Atom;
