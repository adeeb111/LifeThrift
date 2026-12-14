import type { Doc } from '../find';
import type { Stage } from '../runtime';
import type { ProseClaim } from '../developmental/paragraphs';
import { type Kept } from '../space.js';
type Rel = ProseClaim['relation'];
export declare const NEW_DOCS_PER_TURN = 24;
/** Forgets one document: its claims, its place in the order, and that it was refused (forget.ts). Whether it was kept. */
export declare function forgetDoc(path: string): boolean;
/** Forgets every document read ("forget my files"). */
export declare const forgetDocs: () => void;
/** The documents read now (in memory). */
export declare const docIds: () => string[];
export declare const LEARNED = "scholar.learned";
/** One document's claims at one revision; `refused` when it teaches nothing at that revision (aimed at AI tools, or a PDF
 *  with text a reader can't see, checked when the indexer took its bytes); `at` when it was learned (oldest go first). */
export type LearnedDoc = {
    rev: string;
    claims: readonly ProseClaim[];
    at?: number;
    refused?: true;
};
export type Learned = Record<string, LearnedDoc>;
export declare const readLearned: (kept: Pick<Kept, 'getItem'>) => Learned;
/** Why a document teaches nothing at this revision, or null (review 1, H1-22, H8-96, T5-13): words aimed at AI tools in
 *  the part that is read, or a PDF with text a reader can't see. One check for every way scholar learns (a turn, a
 *  study pass, the indexer taking a file). Without the host's check or the bytes nothing can be seen as hidden; a check
 *  that fails refuses, and the document is checked again when it changes. */
export declare function refusal(d: Doc, bytes?: () => Promise<Uint8Array>): Promise<'aimed' | 'hidden' | null>;
export declare function readDoc(P: typeof import('../developmental/paragraphs.js'), d: Doc, rev: string): {
    claims: ProseClaim[];
    read: number;
};
/** A document's revision: by its content (lifecycle.ts docVersion), so no edit goes unseen. */
export declare const revision: (d: Doc) => string;
type Ask = {
    kind: 'check';
    rel: Rel;
    subject: string;
    object: string;
} | {
    kind: 'what';
    rels: Rel[];
    subject: string;
};
/** What is asked, read from a few plain shapes; null for anything else. */
export declare function readQuestion(text: string): Ask | null;
export declare const stage: Stage;
export {};
