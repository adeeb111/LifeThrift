import type { Item } from '../contracts.js';
export type Kind = 'said' | 'answers' | 'life' | 'glossary' | 'pins' | 'entities' | 'lessons';
/** How many pages each kind spreads over (said is the one that grows; the others stay small). */
export declare const PAGES: Record<Kind, number>;
/** Pages kept in memory at once. */
export declare const RESIDENT_PAGES = 8;
/** Moves whenever items of the kind changed, or everything was let go (a new namespace, a forget). */
export declare const epoch: (kind: Kind) => string;
/** The first word of a relation: "car" and "car colour" share a page, so "forget my car" finds both. */
export declare const relHead: (rel: string) => string;
/** The page an item is kept in: by kind, then its subject and the head of its relation. */
export declare const pageOf: (kind: Kind, s: string, rel: string) => string;
/** Pages that could not be read and were moved aside (mem.v2.damaged.*), kept for recovery. */
export declare const damaged: () => string[];
export declare const has: (kind: Kind, it: Pick<Item, 's' | 'rel' | 'id'>) => boolean;
/** The items of one subject and relation head (one page read). */
export declare function find(kind: Kind, s: string, rel: string): Item[];
/** Adds or replaces items by id. `drop`: items of the same page to take away at the same time (a newer fact
 *  replacing an older one is one change, never two). */
export declare function put(kind: Kind, items: Item[], drop?: (x: Item) => boolean): void;
/** Takes away the items that match, in the page of a subject and relation, or (no `where`) in every page of a kind.
 *  How many went. */
export declare function remove(kind: Kind, match: (x: Item) => boolean, where?: {
    s: string;
    rel: string;
}): number;
/** Every page of a kind. */
export declare const pagesOf: (kind: Kind) => string[];
/** Every item of a kind, one page at a time; nothing read here stays in memory. `fn` returning false stops. */
export declare function scan(kind: Kind, fn: (x: Item) => boolean | void): void;
export declare const count: (kind?: Kind) => number;
export declare const byId: (kind: Kind, id: string) => Item | undefined;
/** What this store holds in memory now, in bytes as kept (two a character): the index and the pages in use. */
export declare function residentBytes(): number;
/** Lets go of the pages held in memory (the index too); they are read again when needed. */
export declare function release(): void;
/** Takes away everything this store keeps in the namespace (the marker too). */
export declare function clearAll(): void;
