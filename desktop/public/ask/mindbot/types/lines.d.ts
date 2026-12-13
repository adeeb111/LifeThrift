import { type Doc } from './find';
export type LinesMode = 'list' | 'count' | 'first' | 'last';
export interface LineHit {
    d: Doc;
    where: string;
    page?: number;
    text: string;
    at?: number;
}
export interface LinesAnswer {
    mode: LinesMode;
    hits: LineHit[];
    shown: LineHit[];
    words: string[];
}
export declare const MOST_LINES = 25;
/** What the question wants of the lines, or null when it isn't a list, a count, or the first or last of them. */
export declare function linesMode(q: string): LinesMode | null;
/** The lines of the files that hold every word asked, and what the question wants of them; null when it isn't such a
 *  question, a word asked is in no line, or no line holds them all. */
export declare function linesAnswer(question: string, docs: Doc[]): LinesAnswer | null;
/** The reply's text: the lines as the files have them, with the count or the first / last said plainly. */
export declare function linesText(a: LinesAnswer): string;
/** The reply for such a question (chat.ts), or null: the lines, each cited where it is. */
export declare function linesReply(question: string, docs: Doc[], note: (s: string) => void): {
    kind: 'answer';
    text: string;
    cites: {
        path: string;
        name: string;
        where: string;
        page: number | undefined;
        ver: number | undefined;
        quote: string;
    }[];
    from: 'files';
    fixed: [string, string][];
    state: 'verified';
} | null;
