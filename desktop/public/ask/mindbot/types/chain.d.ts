/** what chain needs of a kept claim */
export interface Fact {
    q: string;
    s: string;
    ss: string;
    v: string;
    o: string;
    os: string;
    neg: boolean;
    if?: string;
    said: string;
}
export interface Chained {
    text: string;
    why: string;
}
/** Loads the table once (about 10 KB). A failure leaves it empty: comparisons are then read only as said. */
export declare function loadRelations(): Promise<void>;
/** an adjective's direct opposites ("old" -> "young", "new") */
export declare function opposites(a: string): string[];
/** An answer worked out along a chain of told facts, or null when the question isn't one or no chain answers it. */
export declare function chained(facts: Fact[], question: string, quote: (s: string) => string, isKind: (thing: string, kind: string) => boolean): Chained | null;
