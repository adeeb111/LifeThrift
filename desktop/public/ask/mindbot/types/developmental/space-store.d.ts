import { type KeptStore } from "../space.js";
import type { LocalStore, Snapshot } from "./v2.js";
/** localStorage holds a few megabytes for the whole page; a snapshot may use this much of it. */
export declare const SPACE_STORE_BYTES: number;
export declare class SpaceStore implements LocalStore {
    private generation;
    private readonly kept;
    private readonly key;
    constructor(o?: {
        space?: string;
        key?: string;
        store?: KeptStore;
    });
    /** Called when the namespace changes: a save must load again first. */
    forgetGeneration(): void;
    private read;
    load(): Promise<Snapshot | null>;
    save(snapshot: Snapshot): Promise<void>;
    /** Stops following the namespace (when the mind using it is let go). */
    close(): void;
}
