export type Book = {
    id: string;
    revision: string;
    text: string;
};
export type Question = {
    subject: string;
    object: string;
    predicate: "subclass" | "member";
};
type Edge = {
    id: string;
    subject: string;
    object: string;
    predicate: "subclass" | "member";
    negative: boolean;
    source: {
        id: string;
        revision: string;
        span: string;
    };
};
export declare function extractTaxonomy(book: Book, learning?: boolean): {
    edges: Edge[];
    unresolved: number;
};
export declare class StudyPipeline {
    private books;
    private memory;
    private revisions;
    private readonly learning;
    constructor(learning?: boolean);
    study(book: Book): {
        accepted: number;
        unresolved: number;
    };
    private replace;
    exportSource(id: string, revision: string): {
        id: string;
        meaning: import("./mir.js").Meaning;
        span: string;
    }[];
    /** Forgets a book and the revisions it was studied at, so studying it again later is new study, not reuse. */
    forget(id: string): boolean;
    answer(q: Question): {
        state: "candidate" | "conflicting";
        proof: string[];
    } | {
        state: "blocked-conflict";
        proof: string[];
    } | {
        state: "negative-report" | "unknown";
        proof: string[];
    };
    verify(q: Question, proof: string[]): boolean;
}
export {};
