import type { Reply } from './chat';
export declare const NO_INDEX = "No folders are indexed yet. Add the folders with your files, then ask again.";
/** A hedge is not a fact ("might be", "reportedly"): such a line is evidence of nothing */
export declare const HEDGE: RegExp;
/** Whether an answer is the kind the question asks for: a "when" needs a time, a "how many / how much" a number */
export declare function kindFits(question: string, answer: string): boolean;
/** One thing an answer rests on: a line, where it came from, what it says of what */
export interface Evidence {
    text: string;
    source: {
        from: 'file';
        name: string;
        path: string;
    } | {
        from: 'you';
    } | {
        from: 'pack';
        name: string;
    };
    /** the label of the line ("Amount due"), and what it says ("$148.00") */
    attribute?: string;
    value?: string;
    type: 'date' | 'amount' | 'count' | 'name' | 'text';
    polarity: '+' | '-';
    hedged: boolean;
}
/** The evidence a file answer rests on: its lines, each with the file that says it */
export declare function evidenceOf(r: Reply): Evidence[];
/** words that make a question about files */
export declare const FILE_WORDS: RegExp;
/** The reply that may be said, judged by every rule (chat.ts respond: every reply goes through here) */
export declare function assemble(text: string, given: Reply): Promise<Reply>;
