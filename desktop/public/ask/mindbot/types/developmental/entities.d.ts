import type { Item } from '../contracts.js';
export interface Entity {
    id: string;
    name: string;
    at: number;
    /** what identifies it: born, birthplace, country (they block a merge when they differ), kind */
    attrs: Record<string, string>;
    /** how it is yours, when it is ("your ISP") */
    note?: string;
}
export interface MergeRecord {
    id: string;
    a: string;
    b: string;
    /** who said they are one: you, or the resolver when the evidence was clear */
    by: 'you' | 'resolver';
    said: string;
    at: number;
    evidence: string[];
    undone?: {
        at: number;
        said: string;
    };
}
export interface Distinct {
    a: string;
    b: string;
    by: 'you' | 'resolver';
    said: string;
    at: number;
}
export interface Book {
    v: 1;
    entities: Entity[];
    merges: MergeRecord[];
    distinct: Distinct[];
    facts: Item[];
}
export interface Candidate {
    id: string;
    name: string;
    score: number;
    reason: string;
    group: string[];
}
export interface Blocked {
    id: string;
    name: string;
    conflicts: string[];
}
export type Resolution = {
    state: 'resolved';
    entity: Candidate;
    candidates: Candidate[];
    blocked: Blocked[];
} | {
    state: 'ambiguous';
    candidates: Candidate[];
    blocked: Blocked[];
} | {
    state: 'new';
    candidates: Candidate[];
    blocked: Blocked[];
};
/** A clear winner scores at least this. */
export declare const SURE = 0.8;
/** Below this a known entity is not a candidate at all. */
export declare const MAYBE = 0.5;
/** Two candidates closer than this are both asked about. */
export declare const CLOSE = 0.15;
/** What identifies a thing: two different values mean two different things. */
export declare const IDENTITY: readonly ['born', 'birthplace', 'country'];
export declare const emptyBook: () => Book;
export interface Forms {
    raw: string;
    plain: string;
    tokens: string[];
    core: string[];
    legal: string;
    initials: string;
}
/** A name in the forms compared: as written, plain (case, accents, possessive and punctuation gone), its core (legal
 *  suffix and a leading "the" gone) and the initials of the core. */
export declare function forms(name: string): Forms;
/** How well a mention fits a name, and why; 0 when it does not. */
export declare function score(mention: string, name: string): {
    score: number;
    reason: string;
};
/** The entity groups: entities linked by merges that stand, each id to the sorted ids of its group. */
export declare function groups(book: Book): Map<string, string[]>;
export declare const entity: (book: Book, id: string) => Entity | undefined;
export declare const groupOf: (book: Book, id: string) => string[];
/** The entity named exactly this (ignoring case, accents and punctuation), if one is. */
export declare const named: (book: Book, name: string) => Entity | undefined;
/** What a group knows about itself: every identifying value of each member (a group may already hold two values only
 *  when a person merged it that way). */
export declare function groupAttrs(book: Book, ids: string[]): Map<string, Set<string>>;
/** Identity evidence that disagrees between two sets of values: "born: 1980 / 1975". */
export declare function conflicts(a: Map<string, Set<string>> | Record<string, string>, b: Map<string, Set<string>> | Record<string, string>): string[];
/** Which known entity a mention means. `attrs`: what the sentence says identifies it (born, country), so a candidate
 *  that disagrees is blocked, never merged. */
export declare function resolve(book: Book, mention: string, attrs?: Record<string, string>): Resolution;
/** A new entity for a name. */
export declare function addEntity(book: Book, name: string, attrs?: Record<string, string>, note?: string): Entity;
/** Records that two entities are one. Refused, with the reasons, when what identifies them disagrees. A merge you
 *  state takes away a "different" you stated before for the two. */
export declare function merge(book: Book, a: string, b: string, o: {
    by: 'you' | 'resolver';
    said: string;
    evidence: string[];
}): {
    ok: true;
    record?: MergeRecord;
} | {
    ok: false;
    conflicts: string[];
};
/** Undoes what joins two entities (the merges on the way from one to the other, newest first) and records them as
 *  different. The records stay, marked undone; the entities and their facts are as they were. The merges undone. */
export declare function unmerge(book: Book, a: string, b: string, said: string): MergeRecord[];
/** Records that two entities are different things, so the resolver never takes one for the other. */
export declare function markDistinct(book: Book, a: string, b: string, by: 'you' | 'resolver', said: string): void;
/** The merge record that stands between two entities of one group, if a direct one does. */
export declare const mergeBetween: (book: Book, a: string, b: string) => MergeRecord | undefined;
/** Every fact of an entity's group, read through the merges that stand. */
export declare const factsOf: (book: Book, ids: string[]) => Item[];
