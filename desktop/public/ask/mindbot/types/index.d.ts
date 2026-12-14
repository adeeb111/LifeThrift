import type { Reply, Sources } from './chat';
export declare function respondOnce(text: string, src: Sources): Promise<Reply>;
import { type Host } from './host';
import { type KeptStore } from './space';
import { type Mode, type ModeInfo, type MemoryInfo } from './modes';
import type { FolderIndex } from './folder-index.js';
import type { MindBotV2 } from './developmental/v2';
import { type IndexJob, type IndexReport, type IndexInfo, type IndexPolicy } from './developmental/restraint';
import { type ResourceSample } from './developmental/resources';
import type { SliceReport, CurriculumProgress } from './developmental/curriculum';
import type { Teacher } from './developmental/mentor';
import type { Atom } from './developmental/mir';
import type { Forgotten } from './forget';
import { type SourceStatus } from './lifecycle';
/** Where MindBot stands (bot.status()): whether the advanced part (the research engine) is on, and why not, and its
 *  sources (lifecycle.ts). */
export interface Status {
    advanced: {
        configured: boolean;
        on: boolean | null;
        error?: string;
        at?: number;
    };
    sources: {
        live: number;
        forgotten: number;
        pending: number;
        cut: number;
        queued: number;
    };
}
export interface MindBot {
    respond(text: string, src: Sources): Promise<Reply>;
    /** whether the conversation itself may be kept between visits (Host.keepConversation): a chat screen keeps it, or
     *  nothing of it on disk, by this one switch */
    readonly keepsConversation: boolean;
    /** Loads, side by side, the code a first answer needs, so the first reply does not wait on it piece after piece
     *  (LifeThrift MB-L08: 30 chunks one after another, 6 s in a dev build). For a host to call when its chat opens,
     *  never on its own: until then MindBot loads nothing. Never throws. */
    warm(): Promise<void>;
    /** your thumbs up (true) or down (false) on a reply it gave, by the reply's text */
    feedback(reply: string, up: boolean): Promise<void>;
    /** Takes back what one reply kept (its `undo`: a name, a rule, a remembered line, a "when I ask, say"), putting back
     *  what was there before. False when the reply kept nothing. Never throws. */
    undo(reply: Reply): Promise<boolean>;
    /** forgets everything this MindBot kept (its namespace only): every key, the research engine, IndexedDB, and what
     *  it holds in memory (forget.ts forgetEverything) */
    forget(): Promise<void>;
    /** Forgets one document from every store that learned from it: file facts, the scholar's reading, what was learned
     *  across files, the research engine (with a tombstone) and claims read in it (forget.ts forgetSource). For a
     *  document removed or replaced in the app. Never throws; idempotent. */
    forgetSource(path: string): Promise<Forgotten>;
    /** Takes back what was learned from one document, from every store (as forgetSource does), without a tombstone: for
     *  a document the app no longer has, or replaced with a new version, which may be learned again when offered. A
     *  folder index given to createMindBot does this itself for a file it replaces or removes. Never throws. */
    retract(path: string): Promise<Forgotten>;
    /** One gentle index pass over the files the app offers (developmental/restraint.ts). Never throws. Background
     *  passes run only when host.backgroundIndexing is true, and not within the cooldown after a full index; manual
     *  (the person asked, "check my files") skips both. */
    index(job: IndexJob, o?: {
        manual?: boolean;
    }): Promise<IndexReport>;
    /** Where indexing stands: the last full index, when it may look again, today's use, a pause. */
    indexing(): IndexInfo;
    /** Idle study of the curriculum built from the education packages (developmental/curriculum.ts): each slice studies
     *  one item (English lessons into the language memory, or package facts), reviews due items (spaced), then sleeps
     *  (consolidates words; the mentor desk checks queued claims). Call it when the app is idle. It waits, doing
     *  nothing, while a turn is waiting, when host.busy() says so, or when `sample` fails mayStudy (resources.ts).
     *  At most 8 slices a call (32 with `deep`, which runs as deep study, modes.ts). Never throws. */
    study(o?: {
        slices?: number;
        sample?: ResourceSample;
        now?: number;
        deep?: boolean;
    }): Promise<SliceReport[]>;
    /** Where the curriculum stands: items studied, what is next, what is due, levels per subject, words kept, claims.
     *  With `subjects`, every count is of those subjects only (a host that shows some subjects; review 1 H10-30). */
    curriculum(o?: {
        now?: number;
        subjects?: (subject: string) => boolean;
    }): Promise<CurriculumProgress>;
    /** A claim read in a document or said in conversation, queued for the mentor desk. It is never answered as fact
     *  until enough teachers agree (checked in study's sleep); false when malformed or already queued. */
    claim(c: {
        atom: Atom;
        negative?: boolean;
        source: string;
    }): Promise<boolean>;
    /** Lets a forgotten document, or a forgotten folder and every document under it, be learned again (lifecycle.ts):
     *  the explicit way back after forgetSource, forgetFolder or "forget my files", for when the person adds it again.
     *  Forgets still under way are finished first. How many tombstones were lifted. Never throws. */
    relearn(pathOrFolder: string): Promise<number>;
    /** Revokes a folder the app removed: every document under it is forgotten from every store (index, file facts,
     *  scholar, what was learned across files, word meanings, the research engine, claims, documents waiting for
     *  study), journalled, and the folder tombstoned until relearn(folder). How many documents went. Never throws. */
    forgetFolder(folder: string): Promise<number>;
    /** Every source in the ledger (lifecycle.ts): live or forgotten, a forget still under way, and how much of it was
     *  read when a cap cut it ("read the first N of M"). Read-only. */
    sources(): SourceStatus[];
    /** Whether the advanced part is on (and why not), and counts of sources. Read-only. */
    status(): Status;
    /** The operating mode MindBot is in (modes.ts: dormant, normal, learning, deep-study) and that mode's budget for
     *  its own added memory, in megabytes. Read-only. */
    mode(): ModeInfo;
    /** This MindBot's memory governor (modes.ts Governor): its estimate of MindBot's own memory against the current
     *  mode's ceiling, and what it shed the last time it went over. Read-only. */
    memory(): MemoryInfo;
    /** The machine it runs on (os/env.ts): OS, CPUs, memory in all and free, its own memory, battery, and how short
     *  the machine is ('ok', 'tight', 'critical'). When short, MindBot holds back by itself: after each turn it lets go
     *  of what it can build again, and background study waits. Null when nothing can be seen. */
    machine(): Promise<(import('./os/env').Machine & {
        pressure: 'ok' | 'tight' | 'critical';
    }) | null>;
    /** What it keeps, for an app's Memory screen (my-mind.ts): the facts you told it with when, taught answers, your
     *  words, each kept part against its budget, and the facts as a map. Real data only. Never throws. */
    mind(): Promise<import('./my-mind').Mind>;
    /** Forgets or corrects one thing kept, the same way a message would. False when it is not kept. Never throws. */
    change(c: import('./my-mind').MindChange): Promise<boolean>;
    /** Erases, for good, everything the user told this MindBot (facts, notes, dates, names, taught answers, lessons with
     *  what they replaced, named people and things, standing rules), as "yes, forget everything" does. Files are not
     *  touched: forgetting a file is the app's (forget.ts). Returns how many facts and lessons went. Never throws. */
    purge(): Promise<number>;
    /** Memory hygiene now (retention.ts): drops what expired in every store, as a quiet spell does. On the turn line,
     *  in this MindBot's own namespace. Never throws. */
    maintain(): Promise<import('./retention').Hygiene>;
    /** Lets this MindBot go for good: its timers stop and it no longer counts as answering, so what MindBots share can be
     *  let go when the others are quiet. What it kept stays kept. A MindBot dropped without close() is let go the same
     *  way when it is collected. */
    close(): void;
    /** The kill switch (Adeeb, 13 December 2026: every app has one, off by default, turned on and off any time so the
     *  app can put its own work first). Whether MindBot is on. */
    readonly on: boolean;
    /** Turns MindBot on: it answers, indexes and studies again, from what it kept. */
    turnOn(): void;
    /** Turns MindBot off: no answers (a reply says it is off), no indexing, no study, no timers; what it built to
     *  answer is let go, so it costs the app nearly nothing. What it kept on disk stays; forgetting still works. */
    turnOff(): Promise<void>;
}
/** A turn that took longer than its limit (createMindBot turnMs) */
export declare class TurnTooLong extends Error {
}
/** Resolves when the last warm-up started has loaded what it loads. */
export declare const warmed: () => Promise<void>;
export declare function createMindBot(o?: {
    host?: Host;
    space?: string;
    /** The research engine (V2). Without `engine`, one is made on first use, kept in this MindBot's namespace through
     *  space.ts (developmental/space-store.ts). */
    research?: {
        engine?: MindBotV2;
        curriculum: string;
        conversation?: boolean;
        refresh?: () => Promise<void>;
        prepare?: () => Promise<void>;
        sourceName?: (id: string) => string;
    };
    /** limits for indexing (developmental/restraint.ts DEFAULT_INDEX_POLICY: 7 days between full indexes, small caps) */
    indexing?: Partial<IndexPolicy>;
    /** After this many milliseconds with no turn, what MindBot built to answer (general knowledge, word tables) is let
     *  go and built again when next needed (idle.ts). 5 minutes unless set; 0 keeps it. Each MindBot has its own. */
    idleMs?: number;
    /** Teachers for the mentor desk. The education packages are always a local teacher. A remote teacher is refused
     *  unless `allowRemote` is true. `agreement`: teachers that must agree before a claim is promoted (default 1). */
    mentor?: {
        teachers?: Teacher[];
        allowRemote?: boolean;
        agreement?: number;
    };
    /** Where this MindBot keeps what it keeps until forgotten, instead of the browser's localStorage. For a Node host,
     *  sqliteStorage(path) from src/node.ts keeps it in a SQLite file in a directory the app chose, so long-term memory
     *  is read a page at a time instead of held in RAM. */
    store?: KeptStore;
    /** Study passes (study()) run in a Node worker thread made for the pass and terminated after it, so the memory a
     *  pass used is given back to the system (worker.ts). On unless false; used only where it can be (Node, MindBot
     *  built to JavaScript, no research engine and no host teachers), otherwise study runs in the app's thread.
     *  `limits`: the worker's resource limits (Node's ResourceLimits), e.g. { maxOldGenerationSizeMb: 96 }. */
    isolate?: boolean | {
        limits?: {
            maxOldGenerationSizeMb?: number;
            maxYoungGenerationSizeMb?: number;
            codeRangeSizeMb?: number;
            stackSizeMb?: number;
        };
    };
    /** The knowledge lifecycle (lifecycle.ts). A forgotten document offered again is refused; with `relearnChanged`
     *  true, one whose content changed since it was forgotten is learned again (off unless set: only relearn() brings
     *  a forgotten document back). */
    lifecycle?: {
        relearnChanged?: boolean;
    };
    /** The folder index on disk (folder-index.ts FolderIndex): questions search it, loading only the files that may
     *  answer, unless a message's Sources give their own `index`. Its working set counts towards this MindBot's memory,
     *  and the governor sheds it first. */
    folder?: FolderIndex;
    /** The memory governor (modes.ts): ceilings by mode in MB (BUDGET_MB unless set), and whether to count the heap
     *  grown since this MindBot was made (Node only; off unless true, since in a host with more than MindBot in it the
     *  heap is not MindBot's alone). */
    memory?: {
        budgets?: Partial<Record<Mode, number>>;
        heap?: boolean;
    };
    /** Study on its own while the app is idle: after this MindBot's quiet spell and `afterMs` more (5 minutes unless
     *  set) with no turn, one study slice at a time, `gapMs` apart (5 s), within the learning ceiling, never during a
     *  turn and stepping back as soon as one comes; it stops when a slice has nothing to do, until the next turn. One
     *  unref'd timer at most; no polling. Off unless true or set (learning on its own has to be asked for). */
    autoStudy?: boolean | {
        afterMs?: number;
        gapMs?: number;
    };
    /** Hold back when the machine is short of memory or on a low battery (os/env.ts pressure): let go of what can be
     *  built again after each turn, and keep background study waiting. On unless false. */
    frugal?: boolean;
    /** The languages this MindBot answers, by code (['en']): the same as Host.languages, which it replaces when given.
     *  A message plainly in another language gets a plain "I only understand English." (Host.words.otherLanguage). */
    languages?: string[];
    /** Start on or off (MindBot.turnOn/turnOff, the app's kill switch). On unless false: an app keeps its switch and
     *  passes it here. */
    on?: boolean;
    /** The longest a turn may take, in ms (30 s unless set): past it the person gets a reply saying so, and the next
     *  turn is not held up by it (review 1, H7-14). */
    turnMs?: number;
}): MindBot;
/** One turn without an instance, in the host, namespace and store set now: on the turn line like every MindBot's turn,
 *  so it never runs beside another and never answers from what another set meanwhile (H7-7). */
export declare function respond(text: string, src: Sources): Promise<Reply>;
export { type Reply, type Sources };
export { replyText } from './reply-text';
export { BUDGET_MB, type Mode, type ModeInfo } from './modes';
/** What MindBot knows about networks, Windows and Linux, and the machine it runs on (know-how.ts), for any part of
 *  an app to use. Loaded on first call: nothing of it is held until then. */
export declare const knowHow: () => Promise<typeof import("./know-how")>;
export type { KeptStore } from './space';
export type { Forgotten } from './forget';
export type { SourceStatus, SourceState } from './lifecycle';
export { setHost, host, type Host, type Measured, type MeasureContext, type Offer, type Understood, type WorkStep } from './host';
export type { Doc, Passage } from './find';
export type { Item, Source, Frame, Evidence, Gap, Scope, Interval } from './contracts';
export { DEFAULT_INDEX_POLICY, isPlaceholderName, type IndexJob, type IndexEntry, type IndexReport, type IndexInfo, type IndexPolicy } from './developmental/restraint';
export { type MemoryInfo } from './modes';
export type { Mind, MindChange, MindFact, MindNode, MindLink } from './my-mind';
export type { PageStore, FolderStats } from './folder-index.js';
/** A heavy job run in the app's own process (Host.run): the app's child process calls this with the job it was handed
 *  and the same store, and sends back what it returns. Study runs here in-process (no second worker inside). */
export declare function runJob(job: import('./host').HeavyJob, store?: KeptStore): Promise<unknown>;
