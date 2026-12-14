import type { KeptStore } from './space.js';
import type { SliceReport } from './developmental/curriculum.js';
import type { ResourceLimits } from 'node:worker_threads';
type Backing = Storage | KeptStore;
/** What a study pass in a worker needs: plain data only. */
export interface StudyJob {
    space: string;
    slices: number;
    deep: boolean;
    now?: number;
    allowRemote: boolean;
    agreement?: number;
}
/** Whether a module URL is this module's own chunk ("worker.js", "worker-<hash>.js"). */
export declare const ownChunk: (url: string) => boolean;
/** The module URL a worker can load to reach workerMain (this module, built: its own chunk of the bundle, so the
 *  worker loads only what study needs), or null when study must stay in this thread: not Node, or MindBot running
 *  from TypeScript sources. */
export declare function workerEntry(): string | null;
/** Runs one study pass in a new worker and terminates it. Store calls and "still idle?" are answered here, from the
 *  main thread's own store. Throws when the worker could not run (the caller then studies in-thread). */
export declare function studyInWorker(o: {
    entry: string;
    job: StudyJob;
    store: () => Backing;
    idle: () => boolean;
    limits?: ResourceLimits;
    budget?: {
        softMb: number;
        hardMb: number;
    };
    ms?: number;
}): Promise<SliceReport[]>;
/** Inside the worker: studies the slices the main thread asked for, keeping everything in the main thread's store,
 *  and posts the reports back. The worker imports this module and calls it. */
export declare function workerMain(): Promise<void>;
export {};
