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
export type Learned = Record<string, {
    rev: string;
    claims: ProseClaim[];
}>;
export declare const readLearned: (kept: Pick<Kept, 'getItem'>) => Learned;
export declare function readDoc(P: typeof import('../developmental/paragraphs.js'), d: Doc, rev: string): {
    claims: ProseClaim[];
    read: number;
};
/** A document's revision: its version or date, and its length, so an edit that keeps the date still counts. */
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
