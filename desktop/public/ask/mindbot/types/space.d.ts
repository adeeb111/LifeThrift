/** A module that holds things in memory between turns registers how to let them go when the namespace changes. */
export declare const onSpace: (reset: () => void) => (() => void);
export declare const nsOf: (name: string) => string;
/** The key prefix for a namespace, by its other name (review 1 H8-84). */
export declare const spaceName: (name: string) => string;
export declare const setSpace: (name: string) => void;
export declare const space: () => string;
/** Lets go of everything modules hold in memory for the namespace, as a change of namespace does (forget.ts, after
 *  what the namespace kept was cleared). Each reset runs even when another fails. */
export declare const letGo: () => void;
interface Kept {
    getItem(k: string): string | null;
    setItem(k: string, v: string): void;
    removeItem(k: string): void;
    keys(): string[];
    clear(): void;
}
/** Where an app keeps what MindBot keeps until forgotten, instead of the browser's localStorage: for a Node host, a
 *  file on disk (src/node.ts sqliteStorage), so long-term memory does not sit in RAM. `keys(prefix)` lists the keys
 *  that start with prefix. */
export interface KeptStore {
    getItem(k: string): string | null;
    setItem(k: string, v: string): void;
    removeItem(k: string): void;
    keys(prefix: string): string[];
    /** Runs several writes as one: all land or none (a SQLite transaction). Optional; batched.ts uses it for a flush. */
    atomic?(writes: () => void): void;
}
/** Sets the store the current MindBot keeps things in (index.ts, at the start of each of its turns). */
/** The store set now (undefined: localStorage), so a step can put it back after working in another. */
export declare const currentStore: () => KeptStore | undefined;
export declare const setStore: (store: KeptStore | undefined) => void;
export declare const readFailed: () => boolean;
export declare const clearReadFailed: () => void;
/** Notes a read that failed (memory.ts, reading a part around another check). */
export declare const markReadFailed: () => void;
/** Kept until forgotten (the store the app gave, or the browser's localStorage, under this namespace). */
export declare const local: Kept;
/** Kept for this conversation only (sessionStorage, under this namespace). */
export declare const session: Kept;
/** Kept until forgotten, always under one named namespace, whichever namespace is current. For work that runs
 *  between turns (indexing in the background), when another MindBot may have set its own namespace meanwhile.
 *  `store`: that MindBot's own store, when its app gave one. */
export declare const localIn: (name: string, store?: KeptStore) => Kept;
export type { Kept };
