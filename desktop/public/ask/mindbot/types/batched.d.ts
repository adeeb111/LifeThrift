import type { KeptStore } from './space.js';
/** A store whose writes go at most once every `everyMs`, in one batch, and at exit. Reads see unwritten changes. */
export declare function batched(store: KeptStore, everyMs?: number): KeptStore & {
    flush(): void;
};
