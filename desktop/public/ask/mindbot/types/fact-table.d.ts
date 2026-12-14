import type { Item } from './contracts';
import type { Kept } from './space';
import type { Fact as V2Fact } from './developmental/v2';
export type Engine = 'v1' | 'v2';
/** One fact as kept: an Item, the source it came from (`src`, the key a forget uses) and the engine that learned it. */
export interface FactRow extends Item {
    engine: Engine;
    src: string;
    /** v1: the line the fact was read from, and the file's name */
    evidence?: string;
    file?: string;
    /** v2: the research engine's own fact, kept whole */
    v2?: V2Fact;
    /** v2: order of learning (the engine reads its facts back in this order) */
    n?: number;
    /** v1: which reader wrote it, when not store.ts ('knowledge': knowledge.ts, rows of spreadsheets, who is whose,
     *  places). Each reader replaces only its own rows of a source; a forget of the source takes them all. */
    via?: 'knowledge';
}
/** Pages per engine. */
export declare const BUCKETS = 256;
/** The one-time move of the research engine's facts out of its snapshot (developmental/fact-store.ts). */
export declare const V2_MOVED = "facts.v2.moved";
/** The fact table in one namespace. Holds only its index in memory; every read goes to the store. Throws when there
 *  is no store to read (plain Node without one): callers keep what they have for the session. */
export declare class FactTable {
    private readonly kept;
    constructor(kept: Pick<Kept, 'getItem' | 'setItem' | 'removeItem' | 'keys'>);
    private index;
    /** Moves with every write, from any reader of the same namespace. */
    gen(): number;
    private aside;
    private page;
    /** Pages that could not be read and were moved aside, kept for recovery. */
    damaged(): string[];
    private write;
    private pages;
    /** How many rows (of one engine, or all). Reads the index only. */
    count(engine?: Engine): number;
    /** Every row of an engine, one page at a time; `fn` returning false stops. Nothing read stays in memory. */
    scan(engine: Engine, fn: (r: FactRow) => boolean | void): void;
    rows(engine: Engine): FactRow[];
    /** The rows of one source (one page read for each engine asked). */
    ofSource(src: string, engine?: Engine): FactRow[];
    /** Every source with rows (of one engine, or all). */
    sources(engine?: Engine): string[];
    /** Puts in place the rows of these sources, for one engine: what each source had before goes in the same change
     *  (a source with no rows given loses all it had). The new generation. */
    replaceSources(engine: Engine, bySource: Map<string, FactRow[]>, via?: FactRow['via']): number;
    /** Every row of one source, from both engines. How many went. */
    forget(src: string): number;
    /** Every row of one engine (or all). */
    clear(engine?: Engine): number;
    /** The research engine's facts, written as a whole: rows not in `facts` go, changed ones are written, the rest are
     *  left as they are (so a save that changed one source writes one page). Order of learning kept in `n`. */
    setV2(facts: readonly V2Fact[]): number;
    /** The research engine's facts, in the order it learned them. */
    v2Facts(): V2Fact[];
    /** Rows whose relation holds every word of `label` ("rent" finds "monthly rent"), and, given `about`, whose subject
     *  is it. Read a page at a time. */
    find(engine: Engine, label: string, about?: string): FactRow[];
}
/** A label read into words: lower case, punctuation and the joins of an engine's names ("monthly-rent") as spaces. */
export declare const words: (s: string) => string[];
/** The research engine's fact as a row: subject, relation and the rest of its arguments as the object. */
export declare function fromV2(f: V2Fact, n: number): FactRow;
/** Prefix of the ids the research engine sees the basic engine's file facts under: a view, never written back. */
export declare const V1_VIEW = "v1-";
/** A file fact (engine v1) as the research engine sees it, or null when it can't be one of its facts. */
export declare function v1AsV2(r: FactRow): V2Fact | null;
