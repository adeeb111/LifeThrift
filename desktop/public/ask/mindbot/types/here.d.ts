export interface Mark {
    title: string;
    page: number;
    level: number;
}
/** What the chat knows of the open file. Pages count from 0. */
export interface Here {
    name: string; /** this version of it: what was read of another is not used */
    rev?: string;
    pages: number;
    outline(): Promise<Mark[]>;
    text(page: number): Promise<string>;
    go(page: number): void;
}
export interface Span {
    title: string;
    from: number;
    to: number;
}
export declare const numberOf: (w: string) => number;
/** How many pages are read for headings when a file has no contents list. */
export declare const HEADING_PAGES = 1500;
/** Chapters: the contents list, or failing that the pages that open with a heading ("Chapter N", "Part N", "Unit 3",
 *  "Introduction", "1. Methods"). */
export declare function chapters(h: Here): Promise<Mark[]>;
/** The part a request names: "chapter 2", "chapter two", "the second chapter", "chapter II", "the last chapter",
 *  "page 5", "pages 3 to 7", "page 5 of chapter 2", "section 3 of chapter 2", "this page", "the next page", "the
 *  start", "the introduction" (a title), or the whole file. null: it names none. */
export declare function partOf(text: string, h: Here, current: number): Promise<Span | 'whole' | null>;
/** A request without its words of asking politely. */
export declare const unpolite: (text: string) => string;
export type DocAsk = {
    kind: 'go';
} | {
    kind: 'summary';
};
/** "go to chapter 2", "summarize chapter 1", "summarize the book", "key points of this page". */
export declare function docAsk(text: string): DocAsk | null;
export interface SummaryLine {
    text: string;
    page: number;
}
/** The most telling sentences of pages from–to, in the order they come: each sentence is weighed by how much of
 *  what the part is about it carries (its words' weight across the part, rare words weighing more), with a little
 *  extra for a part's opening and closing sentences. */
export declare function summarize(h: Here, span: Span | 'whole', most?: number, note?: (s: string) => void): Promise<SummaryLine[]>;
export declare function inOwnWords(lines: SummaryLine[], ask: (system: string, user: string, schema: object) => Promise<string | null>): Promise<SummaryLine[] | null>;
/** The open file asked about (chat.ts): go to a part of it, or sum up a part or all of it. */
export declare function hereTurn(text: string, d: DocAsk, part: Awaited<ReturnType<typeof partOf>>, h: Here, src: {
    model?: boolean;
    ask?: Parameters<typeof inOwnWords>[1];
}, note: (s: string) => void): Promise<import('./chat').Reply>;
