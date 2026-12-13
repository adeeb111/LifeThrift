import type { Doc } from './find';
import { type Kind } from './ontology';
import { type Span } from './when';
export type Wants = 'amount' | 'count' | 'date' | 'list' | 'file' | 'yesno' | 'why' | 'how' | 'text';
export interface Frame {
    wants: Wants;
    kind?: Kind;
    party?: string;
    span: Span | null;
    not: boolean; /** the words left once the parts above are taken out */
    rest: string[];
}
export declare function namesIn(docs: Doc[]): string[];
/** The question as a frame. */
export declare function frameOf(text: string, names: string[], now?: Date): Frame;
/** "the other invoice", "the other one", after a question about one company's: the one other company's (the question
 *  rewritten to name it), or, when there are several, which of them. Null when the message has no "the other". */
export declare function otherOne(prev: string, text: string, docs: Doc[], names?: string[]): {
    q: string;
} | {
    ask: string;
} | null;
/** A frame in a few words, for the steps shown under an answer. */
export declare const frameSaid: (f: Frame) => string;
/** "last month?", "Rogers?", "the receipts?": a short message that only changes the time, the name or the kind of the
 *  question before it, read as that question with the part changed. Null when it says more than that. */
export declare function changedPart(prev: string, text: string, names: string[], now?: Date): string | null;
