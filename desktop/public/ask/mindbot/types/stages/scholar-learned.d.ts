import type { Doc } from '../find';
import type { Kept } from '../space.js';
/** Documents whose claims were learned in the background and kept. */
export declare const learnedPaths: (kept: Pick<Kept, 'getItem'>) => string[];
/** Forgets what the background learned from one document (forget.ts). Whether it had any. */
export declare function forgetLearned(kept: Pick<Kept, 'getItem' | 'setItem'>, path: string): boolean;
/** Reads documents the background indexer took (a study pass, never a turn): their claims are kept so a later turn
 *  needs no reading. Nothing from a document aimed at AI tools. How many documents were read. */
export declare function learnQueued(kept: Pick<Kept, 'getItem' | 'setItem'>, docs: Doc[], idle?: () => boolean): Promise<number>;
