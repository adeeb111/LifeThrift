/** Whether a log line is an error, a warning or neither. */
export declare function lineKind(text: string): 'error' | 'warning' | null;
interface Line {
    s: number;
    text: string;
}
/** The timed lines of a paste, when at least two lines and most of them carry a time; else null. */
export declare const LOG_LINE = 500, LOG_TEXT = 2000000;
export declare function readLog(text: string): Line[] | null;
/** Keeps a log pasted in and says what it holds; null when the text is not a log. */
export declare function keepLog(text: string): string | null;
/** Forgets the log kept. */
export declare const forgetLog: () => void;
export declare const hasLog: () => boolean;
/** A question about the kept log, or null. */
export declare function askLog(text: string): string | null;
export {};
