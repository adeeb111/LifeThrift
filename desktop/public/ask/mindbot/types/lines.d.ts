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
    words: string[]; /** how many of the first or last were asked for ("the first three") */
    n?: number;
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
/** `scope`: which files were read, when they are not all of them (the folder index's files nearest the question, a
 *  time's files, the attached ones): said with the count, never a part counted as the whole (review 1, MB-T09, H1-6). */
export declare function linesReply(question: string, docs: Doc[], note: (s: string) => void, scope?: {
    read?: number;
    of?: number;
    span?: string;
    attached?: boolean;
}): {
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
    state: "inferred" | "verified";
    checks?: {
        label: string;
        ok: boolean;
    }[] | undefined;
} | null;
