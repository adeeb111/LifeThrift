import type { Kept } from './space';
import { type Admit, type SourceStatus } from './lifecycle';
export declare class Ledger {
    private raw;
    private book;
    private readonly kept;
    private readonly relearnChanged;
    constructor(kept: Pick<Kept, 'getItem' | 'setItem'>, o?: {
        relearnChanged?: boolean;
    });
    private now;
    private spelled;
    private k;
    /** The spelling a source is kept under (a forget reaches the stores by it), or the path as given */
    spelling(path: string): string;
    private held;
    private dirty;
    /** Runs `work` with saving held until it ends: one write for many changes (a turn admitting many documents). */
    batch<T>(work: () => T): T;
    /** Whether the research engine's own tombstones were moved in already (migrate). */
    migrated(): boolean;
    private strict;
    private save;
    private folderOf;
    private stopped;
    /** Whether a document may be learned, and how: `hash` is its content now. Records a new or changed hash. */
    admit(path: string, hash: string, now?: number): Admit;
    /** Whether a source is refused (forgotten, under a forgotten folder, or still being forgotten). Records nothing. */
    refused(path: string): boolean;
    /** The tombstone, written before any store is reached: `stores` are those still to forget it. */
    tombstone(path: string, stores: string[], now?: number): void;
    /** A whole folder tombstoned: every file under it, known or not, is refused until relearn(folder). */
    tombstoneFolder(folder: string): void;
    /** "Stop reading my files": from now on no file is learned, a new one in a folder already given included, until a
     *  folder or file is given again (relearn). A stop said again starts over. */
    stopAll(now?: number): void;
    /** Whether "stop reading my files" holds (some folders may have been given again since). */
    isStopped(): boolean;
    /** One store reached for a forget. */
    done(path: string, store: string): void;
    /** Forgets still under way: each source and the stores it is waiting on. */
    pending(): [string, string[]][];
    /** Lifts the tombstone of a source, or of a folder and every source under it, so it may be learned again. Not
     *  while a forget of it is still under way (finish those first): those stay refused. How many were lifted. */
    relearn(pathOrFolder: string): number;
    /** A changed source whose old version could not be taken back (review 1, H1-5): its hash is cleared, so the next
     *  admit finds it changed again and the taking back is tried again. */
    unsettle(path: string): void;
    /** Lets go of a live source's row (a document the app no longer has: bot.retract). A tombstone, or a forget still
     *  under way, stays. Whether a row went. */
    drop(path: string): boolean;
    /** How much of a document was read, when a cap cut it; n >= m clears it. */
    markRead(path: string, n: number, m: number, unit?: 'characters' | 'bytes'): void;
    /** Sources known under a folder (or everywhere), live and forgotten. */
    paths(folder?: string): string[];
    /** One source's status, or undefined. */
    get(path: string): SourceStatus | undefined;
    /** Every source known: what was learned, what was forgotten, what a cap cut short. */
    list(): SourceStatus[];
    /** Folders forgotten as a whole. */
    folders(): string[];
    /** One-time move of the research engine's own tombstones into the ledger (its list stays, as a copy for backups).
     *  Whether this call moved them. */
    migrate(forgotten: readonly string[], now?: number): boolean;
    /** What the research engine reads its tombstones through (v2.ts useLedger). */
    view(): {
        has: (source: string) => boolean;
        add: (source: string) => void;
    };
}
