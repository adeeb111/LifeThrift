import type { LocalStore, Snapshot } from "./v2.js";
export declare class BrowserStore implements LocalStore {
    private readonly db;
    private readonly namespace;
    private generation;
    private constructor();
    static open(namespace: string): Promise<BrowserStore>;
    load(): Promise<Snapshot | null>;
    save(snapshot: Snapshot): Promise<void>;
    close(): void;
}
/** Pages for the folder index (folder-index.ts) in IndexedDB, for a browser or the desktop app's WebView: one database
 *  per name, one object store; a flush is one transaction, keys by prefix through a key range. Without a name, the
 *  database of the namespace the bot works in when it is first used ("<space>-folder"; "mindbot-folder" for the
 *  default one), so two bots on one origin never share a folder index (review 1, T16-1). An open that is blocked
 *  fails instead of waiting for ever (H2-16). */
export declare function idbPages(name?: string): import("../folder-index.js").PageStore;
