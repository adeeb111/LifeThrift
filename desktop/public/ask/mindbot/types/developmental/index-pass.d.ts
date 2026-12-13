import { type Indexer, type IndexContent, type IndexJob, type IndexReport } from "./restraint.js";
export declare const isLowFolder: (path: string) => boolean;
declare const TIMEOUT: unique symbol;
export declare const inputAt: () => number | undefined;
export declare function watchInput(): void;
/** Why a file's content is not worth reading, or null: binary (a NUL in its first 8 KB) or minified (a very long line).
 *  Looks at text, and at the bytes of text-like files; never at more than the first 1 MB. */
export declare function unreadable(path: string, content: IndexContent, maxLine: number): "binary" | "minified" | null;
/** A promise that settles within ms: past it, "timeout" (the work itself goes on, but nothing waits for it). */
export declare function within<T>(work: Promise<T>, ms: number): Promise<T | typeof TIMEOUT>;
/** One index pass of ix (restraint.ts Indexer.run, which catches what it throws). */
export declare function pass(ix: Indexer, job: IndexJob, manual: boolean, report: IndexReport): Promise<IndexReport>;
export {};
