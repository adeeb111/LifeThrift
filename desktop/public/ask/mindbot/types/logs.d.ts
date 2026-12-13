interface Line {
    s: number;
    text: string;
}
/** The timed lines of a paste, when at least two lines and most of them carry a time; else null. */
export declare function readLog(text: string): Line[] | null;
/** Keeps a log pasted in and says what it holds; null when the text is not a log. */
export declare function keepLog(text: string): string | null;
export declare const hasLog: () => boolean;
/** A question about the kept log, or null. */
export declare function askLog(text: string): string | null;
export {};
