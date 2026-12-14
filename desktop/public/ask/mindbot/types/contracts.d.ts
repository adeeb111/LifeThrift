/** Where a piece of knowledge came from: a place in a file, something you said, or what it worked out from others. */
export type Source = {
    from: 'file';
    path: string;
    where: string;
    ver?: number;
} | {
    from: 'you';
    said: string;
    at: number;
} | {
    from: 'concluded';
    rule: string;
    using: string[];
} | {
    from: 'teacher';
    by: string[];
    said: string;
    at: number;
};
/** What kind of knowing it is. Kept apart: a file's word, your word, its own conclusion, and how you like answers. */
export type Known = 'file' | 'said' | 'concluded' | 'preference';
/** One thing known: a fact as subject, relation, object ("Sarah" · "manages" · "David", "you" · "name" · "Sam").
 *  `when` is the time the fact is about, if any; `at` is when it was learned. */
export interface Item {
    id: string;
    s: string;
    rel: string;
    o: string;
    known: Known;
    source: Source;
    at: number;
    when?: string;
    /** how sure: 1 for your own word or an exact table cell, lower for a pattern read from prose */
    confidence: number;
    /** said not to hold ("John doesn't manage David"): a known no, not an unknown */
    negated?: boolean;
    /** which app or part it belongs to; none: everywhere */
    scope?: string;
    /** `scope` read into its parts (developmental/scope-time.ts parseScope); what could not be read stays as text */
    scoped?: Scope;
    /** the time the fact holds, as dates (developmental/scope-time.ts); `when` keeps the words it was said in */
    interval?: Interval;
}
/** Where a fact holds: an organisation, a place, a project. Older facts kept a plain string; what could not be read
 *  into a part stays in `text`. */
export interface Scope {
    org?: string;
    place?: string;
    project?: string;
    text?: string;
}
/** When a fact holds: ISO dates (YYYY-MM-DD), both ends included. A missing end is open ("since 2020", "until 2021"). */
export interface Interval {
    from?: string;
    to?: string;
}
/** A message understood: what it asks for, about what, when, and what "it" or "that" stood for. */
export interface Frame {
    act: 'ask' | 'tell' | 'teach' | 'correct' | 'forget' | 'do' | 'talk';
    /** the relation asked or told ("name", "manages", "amount"), when there is one */
    rel?: string;
    s?: string;
    o?: string;
    when?: string;
    /** words that stood for something earlier ("it" → "my car") */
    resolved?: [string, string][];
}
/** Why an answer is what it is: the items used and how they were combined. Every number and name in the answer is in
 *  one of these, or worked out from them by the named rule. */
export interface Evidence {
    items: Item[];
    rule?: string;
}
/** What can come back instead of an answer, said plainly rather than guessed past. */
export type Gap = {
    gap: 'unknown';
    about: string;
} | {
    gap: 'ambiguous';
    options: string[];
} | {
    gap: 'conflict';
    items: Item[];
} | {
    gap: 'unsupported';
    claim: string;
};
/** An Item as it may be kept, or null when it can't be one (review 1, H2-65, T3-37): a kept copy from an older version
 *  or a damaged store is checked here, where it is read or written, never far away in sorting or wording. Confidence
 *  is held to 0..1 and a missing time is 0 (oldest), so nothing orders by NaN. */
export declare function asItem(x: unknown): Item | null;
