export type StudyDoc = {
    id: string;
    revision: string;
    text: string;
};
export type Evidence = {
    id: string;
    revision: string;
    line: number;
};
export type Claim = {
    subject: string;
    relation: "is-a" | "uses" | "defined-as";
    object: string;
    evidence: Evidence;
};
export declare function extractStudyClaim(line: string, evidence: Evidence): Claim | undefined;
export declare class Scholar {
    private sources;
    private readonly learning;
    constructor(learning?: boolean);
    add(doc: StudyDoc): void;
    study(limit?: number): number;
    forget(id: string): boolean;
    closeBook(id: string): boolean;
    claims(): Claim[];
    about(subject: string): Claim[];
    classify(subject: string, category: string): {
        status: "candidate-inference";
        subject: string;
        category: string;
        proof: Claim[];
    } | undefined;
    gap(subject: string): boolean;
    stats(): {
        documents: number;
        pending: number;
        claims: number;
    };
}
