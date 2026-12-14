import { type Kept } from "../space.js";
import type { ResourceSample, ResourcePolicy } from "./resources.js";
export type IndexPolicy = {
    /** Days to wait after a full index before looking for new or changed files. */
    cooldownDays: number;
    /** Hours between looks when the job can tell an unchanged file without reading it (IndexJob.unchanged): such a
     *  look reads only what changed. */
    recheckHours: number;
    maxFilesPerPass: number;
    maxBytesPerPass: number;
    maxFilesPerDay: number;
    maxBytesPerDay: number;
    /** A larger file is skipped. */
    maxFileBytes: number;
    /** At most this many entries are listed in one pass; the rest wait for the next full index. */
    maxEntries: number;
    /** Work runs this long, then yields and rests. */
    sliceMs: number;
    /** Heap growth allowed during one pass, in MB. Past it the pass stops and resumes later. */
    maxHeapGrowthMB: number;
    /** The share of time indexing may work, 0..1. It rests between slices to keep to it. */
    maxDutyCycle: number;
    /** A read that takes longer than this is given up and the file passed over (a stuck network or sync read). */
    readTimeoutMs: number;
    /** Reading speed, bytes a second at most: it rests after a file to keep to it, so the disk stays free for the app. */
    maxBytesPerSecond: number;
    /** A text file with a line longer than this is minified or generated, not written by a person: passed over. */
    maxLineChars: number;
    /** After the person clicks or types, indexing waits this long before it goes on. */
    inputQuietMs: number;
};
export declare const DEFAULT_INDEX_POLICY: Readonly<IndexPolicy>;
/** One file the host offers. local must be true (or the host's isLocal must say so) for it to be read. */
export type IndexEntry = {
    path: string;
    size?: number;
    modified?: number;
    /** true: its data is on this device. false or absent: it is not read. */
    local?: boolean;
    /** The host knows it lives elsewhere (a cloud file, a network share). */
    remote?: boolean;
    /** Why the lister judged it not local, when it did. */
    why?: SkipReason;
};
export type IndexContent = Uint8Array | string;
export type IndexJob = {
    /** The files to consider. Listing only: nothing is opened here. */
    list(): Iterable<IndexEntry> | AsyncIterable<IndexEntry> | Promise<Iterable<IndexEntry>>;
    /** opts.signal is aborted when the read is given up (past readTimeoutMs): a host that can stop the read should;
     *  opts.maxBytes is the most worth reading: a host that cannot tell the size first should stop past it. */
    read(entry: IndexEntry, opts?: {
        signal?: AbortSignal;
        maxBytes?: number;
    }): Promise<IndexContent>;
    /** What to do with a file's content (turn it into text units, learn from it). */
    take(entry: IndexEntry, content: IndexContent): void | Promise<void>;
    /** True when the file is kept as it is now (same date): it is not read again. */
    unchanged?(entry: IndexEntry): boolean | Promise<boolean>;
    /** The folders list() walks, when it gives every file under them (not only new or changed ones): a file kept from
     *  under them that a whole listing no longer has is gone (review 1, H1-10). */
    roots?: readonly string[];
    /** Called after a whole listing (not cut at maxEntries) with every path it gave, under `roots`. */
    gone?(listed: ReadonlySet<string>): void | Promise<void>;
};
export type SkipReason = "remote" | "host-remote" | "placeholder" | "not-local" | "unsure" | "symlink" | "too-big" | "error" | "timeout" | "binary" | "minified";
export type IndexStatus = "done" | "partial" | "cooling" | "off" | "busy" | "paused" | "running" | "daily-cap";
export type StopReason = "files" | "bytes" | "day-files" | "day-bytes" | "memory" | "busy" | "input" | "device" | "error";
export type IndexReport = {
    status: IndexStatus;
    /** One plain line for the person or the host's log. */
    message: string;
    /** While cooling down: when it may look for new files again (ms since 1970). */
    until?: number;
    files: number;
    bytes: number;
    /** Files not read again because they had not changed. */
    same?: number;
    /** Up to 100 skipped files with the reason; skippedCount counts them all. */
    skipped: {
        path: string;
        reason: SkipReason;
    }[];
    skippedCount: number;
    stoppedBy?: StopReason;
    /** For a device stop: the reason mayStudy gave. For an error: what failed. */
    detail?: string;
    /** Time spent working and resting in this pass, ms. */
    workMs: number;
    /** The policy keys the host gave that were not usable, and so kept their defaults (review 1, H8-84). */
    policy?: string;
    restMs: number;
};
export type IndexInfo = {
    lastFull: number | null;
    until: number | null;
    inPass: boolean;
    paused: string | null;
    today: {
        files: number;
        bytes: number;
    };
};
type State = {
    v: 1;
    lastFull: number | null;
    /** The last path finished in the pass under way; null when no pass is under way. */
    cursor: string | null;
    inPass: boolean;
    day: string;
    dayFiles: number;
    dayBytes: number;
    paused: string | null;
    /** Files whose read failed or timed out, by attempts: tried again (up to 3 times) before the pass is done, never
     *  passed over for the whole cooldown (review 1, H1-33). */
    retry?: Record<string, number>;
    /** Where in the listing this window starts: a listing cut at maxEntries goes on from here next pass, so files past
     *  the cut are reached (review 1, H8-86). */
    listFrom?: number;
};
export type IndexerOptions = {
    /** The namespace its state is kept under (the MindBot's space). */
    namespace: string;
    policy?: Partial<IndexPolicy>;
    /** Background passes run only while this says true. Off by default. */
    background?: () => boolean;
    /** The host is busy (a long job, the person typing): stop and resume later. */
    busy?: () => boolean;
    /** A file in a low-priority folder (Downloads, Documents, Desktop unless set): read after every other. */
    low?: (path: string) => boolean;
    /** When the person last clicked or typed (ms, the same clock as now). In a browser it is watched without this. */
    lastInput?: () => number | undefined;
    /** The host's own check that a file's data is on this device (true), or not (false), or unknown (undefined). */
    isLocal?: (path: string) => boolean | undefined;
    /** Device samples for mayStudy (resources.ts); a pass waits when it says no. */
    sample?: () => ResourceSample;
    resourcePolicy?: ResourcePolicy;
    store?: Pick<Kept, "getItem" | "setItem" | "removeItem">;
    now?: () => number;
    clock?: () => number;
    heapBytes?: () => number | undefined;
    /** Yields to the app for ms milliseconds (0: just a tick). */
    rest?: (ms: number) => Promise<void>;
};
export declare const dayOf: (t: number) => string;
/** A cloud placeholder by its name: iCloud keeps a file that is not downloaded as ".name.icloud". */
export declare function isPlaceholderName(path: string): boolean;
/** The policy with each unusable key kept at its default, and the keys that were not usable. */
export declare function checkPolicy(given: Partial<IndexPolicy> | undefined): {
    policy: IndexPolicy;
    bad: string[];
};
export declare class Indexer {
    readonly policy: IndexPolicy;
    /** @internal */ readonly o: IndexerOptions;
    /** @internal */ readonly store: Pick<Kept, "getItem" | "setItem" | "removeItem">;
    /** @internal */ readonly ns: string;
    /** The policy keys that were not usable (each kept its default), said in one line; null when all were. */
    readonly policyProblem: string | null;
    /** @internal */ readonly lease: string;
    constructor(options: IndexerOptions);
    /** @internal */ now(): number;
    /** @internal */ load(): State;
    /** @internal */ save(state: State): void;
    /** @internal */ until(state: State): number | null;
    /** Where indexing stands, for the host's settings page or "is my index ready". */
    info(): IndexInfo;
    /** Lets indexing run again after an error paused it. */
    resume(): void;
    /** Stops indexing until resume() or a manual re-index. */
    pause(why?: string): void;
    /** Forgets everything indexing kept (when the person says "forget my files"). */
    forget(): void;
    /** @internal Takes or renews the lease on this namespace's store: false when another tab or process holds it. The
     *  write is read back, so of two that wrote at once only the last one goes on. */
    hold(): boolean;
    /** @internal */ release(): void;
    /** One index pass. Never throws: every outcome is a report. manual: the host asked for it now (skips the cooldown
     *  and runs even when background passes are off). */
    run(job: IndexJob, options?: {
        manual?: boolean;
    }): Promise<IndexReport>;
    /** @internal */ ask<T>(f: (() => T) | undefined, fallback: T, onError: T): T;
}
export {};
