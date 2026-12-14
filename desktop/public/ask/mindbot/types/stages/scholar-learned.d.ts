import type { Doc } from '../find';
import type { Kept } from '../space.js';
/** Documents whose claims were learned in the background and kept. */
export declare const learnedPaths: (kept: Pick<Kept, 'getItem'>) => string[];
/** Forgets what the background learned from one document (forget.ts). Whether it had any; throws when it could not be
 *  forgotten (storage refused the write), so the forget says it failed (review 1, T5-12). */
export declare function forgetLearned(kept: Pick<Kept, 'getItem' | 'setItem'>, path: string): boolean;
/** Keeps that a document teaches nothing at its revision (the indexer saw it refused, with its bytes), so neither a
 *  study pass nor a turn learns from it, even where a turn can't run the check. */
export declare function refuseLearned(kept: Pick<Kept, 'getItem' | 'setItem'>, d: Doc, now?: number): boolean;
/** Reads documents the background indexer took (a study pass, never a turn): their claims are kept so a later turn
 *  needs no reading. Nothing from a document aimed at AI tools (refusal(); hidden PDF text is checked when the indexer
 *  takes the bytes). How many documents were read, and the documents not reached (busy, or past this pass's share),
 *  for the caller to keep waiting (review 1, H1-34). */
export declare function learnQueued(kept: Pick<Kept, 'getItem' | 'setItem'>, docs: Doc[], idle?: () => boolean, now?: number): Promise<{
    read: number;
    left: Doc[];
}>;
