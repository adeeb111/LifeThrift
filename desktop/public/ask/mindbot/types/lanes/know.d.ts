import type { Reply, Sources } from '../chat-types';
export declare const DEV_CUE: RegExp;
export declare const DESIGN_CUE: RegExp;
export declare const SCREEN_CUE: RegExp;
export declare const CORE_CUE: RegExp;
/** What MindBot knows of a question, from its knowledge packs in order (win, transfer, dev, design, scenes, core, net),
 *  a pack that answered one like it before asked first (routes.ts); "I don't know …" only when no pack knew more. */
export declare function knowHow(asked: string, src: Sources): Promise<string | null>;
export declare function knownTurn(text: string, src: Sources): Promise<Reply | null>;
