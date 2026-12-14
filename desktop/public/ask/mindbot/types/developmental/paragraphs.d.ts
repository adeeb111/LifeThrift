export type ProseClaim = {
    subject: string;
    relation: "is-a" | "has" | "uses" | "part-of" | "located-in" | "defined-as";
    object: string;
    negative: boolean; /** said in the past ("was", "were"): held once, not said to hold now */
    past?: boolean;
    doc: string;
    revision: string;
    sentence: number; /** which part of the document (a page, a line) the sentence is in, when it was read part by part */
    unit?: number;
};
export type Skipped = {
    sentence: number;
    why: "hedged" | "too-long" | "no-shape" | "question";
};
/** A name as a claim keeps it: lower case, no leading article, at most five plain words; undefined when it isn't
    one (a pronoun, a number, punctuation). The singular too, for "whales" against "whale". */
export declare function nounPhrase(raw: string): string[];
/** The sentence a claim came from, by its number, as readProse counted them. */
export declare function sentenceAt(text: string, n: number): string | undefined;
export declare function readProse(doc: {
    id: string;
    revision: string;
    text: string;
}): {
    claims: ProseClaim[];
    skipped: Skipped[];
};
export type Finding = {
    subject: string;
    relation: ProseClaim["relation"];
    object: string;
    state: "supported" | "denied" | "disputed";
    for: string[];
    against: string[];
};
/** Many documents. Each document counts once per claim, however many times it repeats it. */
export declare class Library {
    private docs;
    add(doc: {
        id: string;
        revision: string;
        text: string;
    }): {
        claims: number;
        skipped: number;
    };
    /** Claims already read (readProse, part by part), kept for the document as it is at this revision. */
    keep(id: string, revision: string, claims: ProseClaim[]): void;
    /** The revision kept for a document, or undefined when it isn't kept. */
    revisionOf(id: string): string | undefined;
    ids(): string[];
    /** The claims kept for one document. */
    claimsOf(id: string): readonly ProseClaim[];
    /** How many claims are kept, across all documents. */
    get size(): number;
    forget(id: string): boolean;
    findings(minDocuments?: number): Finding[];
    about(subject: string): Finding[];
}
