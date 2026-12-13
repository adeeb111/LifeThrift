import type { KeptStore } from './space.js';
/** A store for createMindBot({ store }) kept in a SQLite file at `path` (the app's own data directory). Writes go in
 *  batches at most every 10 s (`everyMs`; false: each write at once, its own transaction), at the end of each turn
 *  and on close(). Keys are listed by prefix with an index, so a namespace's keys are found without reading the
 *  values. Throws only when the file cannot be opened. */
export declare function sqliteStorage(path: string, o?: {
    everyMs?: number | false;
}): KeptStore & {
    close(): void;
    flush(): void;
};
/** Pages for the folder index (folder-index.ts) in a SQLite file at `path` (the app's own data directory; it may be
 *  the same file as sqliteStorage's, in a table of its own). A flush is one transaction. Throws only when the file
 *  cannot be opened. */
export declare function sqlitePages(path: string, table?: string): import('./folder-index.js').PageStore & {
    close(): void;
};
