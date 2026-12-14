import type { MindBotV2 } from './developmental/v2';
import type { Kept } from './space';
import type { Ledger } from './ledger';
/** What forgetting reaches that only the MindBot knows: its research engine (opened if needed, null when there is
 *  none to reach; it throws when there is one it could not open, so the forget stays pending), where its curriculum
 *  is kept, its indexing record, its ledger of sources (lifecycle.ts: the tombstone and the journal of what each
 *  forget still has to reach) and the documents waiting for a study pass. */
export interface Reach {
    engine?: () => Promise<MindBotV2 | null>;
    kept?: Pick<Kept, 'getItem' | 'setItem'>;
    indexing?: () => {
        forget(): void;
    };
    ledger?: Ledger;
    queued?: {
        drop(match: (path: string) => boolean): number;
    };
    /** the folder index on disk the MindBot was given (folder-index.ts): a forgotten file leaves it */
    folder?: {
        remove(path: string, o?: {
            retract?: boolean;
        }): Promise<boolean>;
        list(): Promise<string[]>;
    };
}
/** Which stores held something of what was forgotten. */
export interface Forgotten {
    files: boolean;
    scholar: boolean;
    knowledge: boolean;
    graph: boolean;
    engine: boolean;
    claims: number;
    failed: string[];
    vocab?: boolean; /** rows of the one fact table (fact-table.ts), from either engine */
    facts?: boolean; /** the folder index on disk */
    folder?: boolean; /** what was kept about it elsewhere: opened-for questions, notes, pins */
    derived?: boolean;
}
/** Every store a forget reaches, in order: the journal (lifecycle.ts) keeps those not yet reached. */
export declare const STORES: readonly ['folder', 'files', 'scholar', 'knowledge', 'graph', 'vocab', 'engine', 'facts', 'claims', 'derived'];
/** Forgets one document from every store. A journalled operation: the tombstone (and the list of stores to reach) is
 *  written to the ledger first, then each store is reached and ticked off; a store that fails stays on the list and
 *  is retried each turn (finishForgets), and the tombstone keeps the document from being learned again meanwhile.
 *  `tombstone: false` retracts instead (a changed document: what was learned from its old version goes, nothing is
 *  tombstoned). Never throws. */
export declare function forgetSource(path: string, reach?: Reach, o?: {
    tombstone?: boolean;
    only?: readonly string[];
}): Promise<Forgotten>;
/** Finishes the forgets a failure left under way (each source's stores still to reach), at start-up and before each
 *  turn. How many stores were reached now. Never throws. */
export declare function finishForgets(reach: Reach): Promise<number>;
/** Every source a store holds under a folder (or one path), from every store that can list them. */
export declare function sourcesUnder(folder: string, reach?: Reach): Promise<string[]>;
/** The folder a "forget Downloads" names, among the folders read: by its last name, or its whole path; with "my",
 *  "the", "folder" or "files" around it. null when the words name none of them (so they are some other forget). */
export declare function folderNamed(text: string, folders: string[]): {
    folder: string;
} | {
    which: string[];
} | null;
/** "forget Downloads": the folder named let go (by `drop`), and the reply; null when the words name no folder read. */
export declare function forgetNamed(text: string, folders: string[], drop: (folder: string) => Promise<number>): Promise<string | null>;
/** A forget that did not reach everything: `stopped` when the tombstone holds (what is left is retried from the
 *  journal each turn), not when even that could not be written. */
export declare class NotWhole extends Error {
    readonly stopped: boolean;
    readonly failed: string[];
    constructor(stopped: boolean, failed: string[]);
}
/** Revokes a folder: every source under it, in every store (forgetSource each, journalled), and the folder itself
 *  tombstoned so a file under it, known or new, is not learned until relearn(folder). How many sources went. */
export declare function forgetFolder(folder: string, reach?: Reach): Promise<number>;
/** "Forget my files": each document given forgotten everywhere (tombstoned, journalled), then every file cache and
 *  the indexing record. How many documents any store held something of. Throws NotWhole, after doing all it could,
 *  when a store could not be reached. */
export declare function forgetFiles(paths: string[], reach?: Reach): Promise<number>;
/** Everything the namespace keeps, in storage and in memory. `before` runs first (the host's research refresh, the
 *  engine cleared), `after` last (a made engine opened again on the empty namespace). Never throws. */
export declare function forgetEverything(o: {
    before?: (() => unknown)[];
    after?: (() => unknown)[];
    space: string;
    indexing?: () => {
        forget(): void;
    };
}): Promise<string[]>;
