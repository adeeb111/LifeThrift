import type { Stage } from '../runtime';
import { FactTable, type FactRow } from '../fact-table';
/** The learned facts that answer "what is the <rel> of <s>?" (or "what is <s>'s <rel>?"), best first. */
export declare function learnedAnswer(text: string, table?: FactTable): {
    rows: FactRow[];
    rel: string;
    about?: string;
} | null;
export declare const stage: Stage;
