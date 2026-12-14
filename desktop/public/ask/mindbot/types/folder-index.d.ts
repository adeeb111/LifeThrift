import { type Doc, type Corpus, type Passage } from './find.js';
import { type KeptStore } from './space.js';
import { type Admit } from './lifecycle.js';
export { idbPages } from './developmental/browser-store.js';
/** Where the index keeps its pages. `write` applies every change at once (null deletes), in one transaction where
 *  the store has them. `keys` lists the keys that start with a prefix. */
export interface PageStore {
    get(key: string): string | null | Promise<string | null>;
    write(changes: [string, string | null][]): void | Promise<void>;
    keys(prefix: string): string[] | Promise<string[]>;
}
/** Pages in memory (tests, or a host with nowhere to keep them). */
export declare function memoryPages(): PageStore & {
    size(): number;
};
/** Pages in a store an app already gave MindBot (createMindBot({ store })), under a prefix: by default the current
 *  namespace's ("mindbot.folder." for the default one), so two MindBots sharing a store keep two indexes (review 1,
 *  T15-1). */
export declare function keptPages(store: KeptStore, prefix?: string): PageStore;
/** The knowledge lifecycle a MindBot puts on the folder index it was given (createMindBot({ folder }), lifecycle.ts):
 *  each file added is admitted with its content hash first. A forgotten file (or one under a forgotten folder) is
 *  refused and not indexed; a changed one replaces the old version, and what was learned from that version is taken
 *  back (`retract`, which must not wait on the folder index). A file removed is retracted too. */
export interface FolderGate {
    admit(path: string, hash: string): Admit | Promise<Admit>;
    retract(path: string): void;
}
export interface FolderStats {
    files: number;
    pieces: number;
    words: number; /** bytes of the working set in memory now */
    working: number;
    cacheBytes: number;
}
/** A file in a folder that is read on its own, without the person picking it: Downloads, Documents, Desktop. First to
 *  be cut when space runs out, and read last. */
export declare const isLowFolder: (path: string) => boolean;
/** The folder index. Every call is safe to make at any time: calls run one after another. Writes are kept in memory
 *  and flushed together (when more than `flushBytes` wait, on flush(), and before a search sees them it reads them
 *  from memory), so a crash loses at most the files added since the last flush, never half a file. */
export declare class FolderIndex {
    private pages;
    private cache;
    private vocabs;
    private dirty;
    private dirtyVocab;
    private dirtyBytes;
    private flushBytes;
    private meta;
    private chain;
    private gate;
    private maxLen;
    private low;
    /** maxWords: the words it keeps at most (about 24 bytes on disk a word, so 12 million is about 300 MB, Topogram's
     *  limit); past it files are cut, low-priority folders first (`low`: Downloads, Documents and Desktop unless set),
     *  then the oldest. A cut file is remembered with its date, so it is not read again until it changes. */
    constructor(pages: PageStore, o?: {
        cacheBytes?: number;
        flushBytes?: number;
        maxWords?: number;
        low?: (path: string) => boolean;
    });
    private serial;
    private read;
    private put;
    private vocab;
    private vocabForWrite;
    private loadMeta;
    /** Puts the knowledge lifecycle of a MindBot on this index (createMindBot({ folder }) does), or takes it off (null).
     *  One MindBot's at a time: give each MindBot its own folder index. */
    useGate(gate: FolderGate | null): void;
    /** Adds a file, or replaces it when its path is already indexed. With a MindBot's lifecycle on it (useGate), a
     *  forgotten file is not added, and what was learned from the version a changed file replaces is taken back. */
    add(d: Doc): Promise<void>;
    /** Adds many files and flushes once. */
    addMany(ds: Iterable<Doc>): Promise<void>;
    /** Removes a file (by its path); false when it was not indexed. With a MindBot's lifecycle on it, what was learned
     *  from the file is taken back too, unless `retract` is false (a forget that reaches every store itself). */
    remove(path: string, o?: {
        retract?: boolean;
    }): Promise<boolean>;
    private retract;
    private headOf;
    private putNow;
    private fitNow;
    /** Whether a file is indexed. */
    /** Whether a file is indexed (or was cut for space) as it was at `modified`: then it need not be read again. */
    same(path: string, modified: number): Promise<boolean>;
    /** The files cut for space (their paths), since none were. */
    cut(): Promise<string[]>;
    has(path: string): Promise<boolean>;
    /** The paths of every indexed file. */
    list(): Promise<string[]>;
    /** Writes what waits in memory to the store, in one go. */
    flush(): Promise<void>;
    /** Lets go of the pages kept in memory (writes are flushed first). The index stays whole on disk. */
    shed(): Promise<void>;
    /** Sets the byte cap of the pages kept in memory (the memory governor lowers it under pressure). */
    setCacheBytes(n: number): void;
    /** Bytes the index holds in memory now: cached pages and writes not yet flushed. */
    workingBytes(): number;
    stats(): Promise<FolderStats>;
    /** Files by path, loaded from disk (whole). */
    docs(paths: string[]): Promise<Doc[]>;
    /** Every indexed file, loaded from disk: for a question about all of them (a sum of every invoice). The files are
     *  let go with the turn. */
    all(): Promise<Doc[]>;
    /** The passages that best fit the question, as find.ts retrieve finds them over every file of the index. */
    search(question: string, k?: number): Promise<Passage[] & {
        fixed: [string, string][];
        absent: string[];
    }>;
    /** The files most likely to hold the answer to a question (the best `files` by their best piece, scored as the
     *  search scores them), loaded from disk, with the index's figures for all its files. A small index (64 files or
     *  fewer) gives every file and no figures, so the search is exactly the search over every file. */
    /** How many files are indexed (without reading any). */
    size(): Promise<number>;
    around(question: string, o?: {
        files?: number;
    }): Promise<{
        docs: Doc[];
        corpus: Corpus | null;
    }>;
    private docOf;
    private addNow;
    private removeNow;
    private flushNow;
}
