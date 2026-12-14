/** Ask's own fixed words (the replies said whole; lines with a {v} or {addr} keep them). */
export declare const ASK_WORDS: string[];
export interface Pack {
    code: string;
    language: string;
    lines: Record<string, string>;
}
/** Every English line Ask says, once each. */
export declare function englishLines(): string[];
/** The file to translate: what it is, how to translate it, and every line (English = English, to be replaced). */
export declare function template(): string;
/** A translation read and checked: a line is used only when it keeps the same {addr} and {v} places, is not empty and
 *  is not far longer than the English; any other line stays English. Null when the file is not a translation. */
export declare function readPack(name: string, text: string): Pack | null;
/** The translations in the folder, read again (the desktop app writes the English file there each time). */
export declare function loadPacks(read: (template: string) => Promise<{
    dir: string;
    files: [string, string][];
}>): Promise<{
    dir: string;
    packs: Pack[];
}>;
/** True once the folder has been read this session. */
export declare const packsRead: () => boolean;
/** Uses a translation already read (tests, and the web app's own). */
export declare const usePack: (p: Pack) => void;
/** Ask's language now ('' is English). */
export declare const language: () => string;
export declare function setLanguage(code: string): void;
/** A line of Ask's in its language now: the translation when there is one, else the English. */
export declare const tr: (en: string) => string;
/** The name of a language Ask has. */
export declare const nameOf: (code: string) => string;
export declare const has: (code: string) => boolean;
/** The language a message is written in, when its letters say so (most of its letters in that script; a script
 *  several languages share is split by their own letters, in turn.ts). */
export declare function scriptOf(text: string): {
    code: string;
    name: string;
} | null;
/** A language's English name ("fr" is "French"); the code itself when it isn't one known here. */
export declare const englishName: (code: string) => string;
/** The language a message is plainly written in (turn.ts, the same reading triage makes). Null when it
 *  can't tell, which includes English. */
export declare function languageOf(text: string): {
    code: string;
    name: string;
} | null;
/** The reply to a message in a language the host doesn't answer (Host.languages), or null when it may be read: the
 *  host's own words (Host.words.otherLanguage), else "I only understand English." with the languages it has. */
export declare function outsideLanguages(text: string, languages: string[] | undefined, own?: string): string | null;
