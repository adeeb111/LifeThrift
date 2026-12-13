import type { Doc } from './find';
export interface Learned {
    files: number;
    /** names seen in more than one file, most files first */
    names: {
        name: string;
        files: {
            path: string;
            name: string;
        }[];
    }[];
    /** lines in nearly every file (at least 3, and half of them) */
    repeated: {
        line: string;
        files: number;
    }[];
}
/** What the files indexed now teach (worked out once per set of files: the same files give it back at once). */
export declare function learnedFrom(docs: Doc[], o?: {
    names?: boolean;
}): Learned;
/** A passage made only of lines that are in nearly every file (a footer, a disclaimer). */
export declare function boilerplate(text: string, l: Learned): boolean;
/** "What have you learned from my files?" */
export declare const ASKS_LEARNED: RegExp;
