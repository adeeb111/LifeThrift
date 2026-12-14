import type { Reply, Sources } from '../chat-types';
export declare const DEV_CUE: RegExp;
export declare const DESIGN_CUE: RegExp;
export declare const SCREEN_CUE: RegExp;
export declare const CORE_CUE: RegExp;
/** What MindBot knows of a question, from its knowledge packs in order (win, transfer, dev, design, scenes, core, net);
 *  "I don't know …" only when no pack knew more. */
export declare function knowHow(asked: string, src: Sources): Promise<string | null>;
/** The reply for a question the packs know, with the pack it came from (review 1, H3-28: never a bare line). */
export declare function knowHowReply(asked: string, src: Sources): Promise<Reply | null>;
/** The packs asked in order; the first that knows answers. Exported for its tests. */
type Pack = [string, (a: string) => boolean | Promise<boolean>, () => Promise<string | null>];
export declare function firstAnswer(given: (Pack | [string, () => Promise<string | null>])[], asked: string, note: (w: string) => void): Promise<{
    text: string;
    pack?: string;
} | null>;
/** Whether an answer speaks to every content word of the question (a word, or one starting the same 4 letters). */
export declare function covers(q: string, a: string): boolean;
export declare function knownTurn(text: string, src: Sources): Promise<Reply | null>;
export {};
