import type { Kept } from '../space.js';
import type { LocalStore, Snapshot, Fact } from './v2.js';
import { FactTable } from '../fact-table.js';
/** File facts the engine sees at most (its snapshot holds at most 8,192 facts; the rest stays for its own). */
export declare const V1_VIEW_MAX = 2048;
export declare class FactTableStore implements LocalStore {
    private readonly inner;
    private readonly kept;
    readonly table: FactTable;
    private readonly fileFacts;
    constructor(inner: LocalStore, kept: Kept, o?: {
        fileFacts?: boolean;
    });
    /** Whether the snapshot's facts were moved into the table already. */
    moved(): boolean;
    /** Moves facts kept the old way into the table (an engine the app made, opened before it was given the table, or a
     *  snapshot written by an older release, even after an earlier move: review 1, H2-23). Facts the table holds already
     *  stay as the table has them. Whether this call moved any. */
    adopt(facts: readonly Fact[]): boolean;
    load(): Promise<Snapshot | null>;
    save(next: Snapshot): Promise<void>;
}
