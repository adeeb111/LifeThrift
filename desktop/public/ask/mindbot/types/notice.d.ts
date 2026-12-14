import type { Doc } from './find';
export type Rule = 'twice' | 'sum' | 'due' | 'stale' | 'ending' | 'rise' | 'newer';
export interface Note {
    id: string;
    rule: Rule;
    text: string;
    files: {
        path: string;
        name: string;
    }[];
    at: number;
}
export declare const RULE_LABEL: Record<Rule, string>;
/** Every note the files support now, most important first. */
export declare function findNotes(docs: Doc[], now?: number): Note[];
/** The notes said so far, newest last (Memory lists them; each can be removed). */
export declare const noticed: () => Note[];
export declare const mutedRules: () => Rule[];
/** Forgets every note about a file (a forgotten file, forget.ts): the notes, and the ids that name it (they hold its
 *  path). The file itself is refused from then on, so its notes are not made again. How many went. */
export declare function dropNotesOf(path: string, same: (p: string) => boolean): number;
/** Removes a note from the list; it is never said again. */
export declare function forgetNote(id: string): void;
/** "Useful": its kind counts for more from now on. "Not useful": that note never again, and its kind counts for less.
 *  Undo takes either back (a tap by mistake). */
export declare function rate(id: string, rule: Rule, how: 'useful' | 'dull', undo?: boolean): void;
export declare const notUseful: (id: string, rule: Rule) => void;
/** How you have rated each kind so far (Memory shows it, with Reset). */
export declare const ratings: () => {
    rule: Rule;
    good: number;
    dull: number;
}[];
/** Forgets your ratings of a kind. */
export declare function resetRule(rule: Rule): void;
/** "Mute this kind", and back. */
export declare function mute(rule: Rule, on?: boolean): void;
/** The one note worth saying now, or null: not said before, not removed, its kind not muted, and still worth more than
 *  the times you said its kind was not useful. */
export declare function pick(docs: Doc[], now?: number): Note | null;
/** Checks, at most once every 4 hours, and says one note when there is one worth saying. */
export declare function noticeNow(docs: Doc[], post: (n: Note) => void, now?: number): Note | null;
