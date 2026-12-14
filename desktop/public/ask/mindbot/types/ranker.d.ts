export interface Shown {
    path: string;
    page?: number;
    f: number[];
}
type Lesson = {
    win: number[];
    lose: number[];
};
/** What a passage is, as the ranker sees it (each 0 to 1). */
export declare function features(p: {
    score: number;
    sure?: number;
    near?: number;
    covered: number;
    named?: boolean;
    modified?: number;
    path: string;
}, top: number, now?: number): number[];
/** Remembers the passages an answer had (the last 30 answers). */
export declare function rememberShown(question: string, list: Shown[]): void;
/** A lesson from what you did: you opened this source (good), or said it was not right (not good). */
export declare function learnFrom(question: string, path: string, good: boolean): void;
/** Whether the ranker has learned enough to be used. */
export declare const ready: () => boolean;
/** How many lessons it has learned from. */
export declare const learnedCount: () => number;
/** The first `top` passages put in the order the ranker prefers (the rest stay where they were); unchanged until ready. */
export declare function rerank<P>(ps: P[], f: (p: P) => number[], top?: number): P[];
/** Forgets every lesson ("Clear" in Memory), and what recent answers showed, so opening an old answer's source does not
 *  teach it all again (review 1, T4-7). */
export declare function forgetRanker(): void;
/** For tests: the lessons as they are. */
export declare const _lessons: () => Lesson[];
export {};
