export type { Cite, Reply, Msg, Sources } from './chat-types';
import type { Cite, Reply, Msg, Sources } from './chat-types';
import type { WorkStep } from './host';
export { aboutMe, clockAsked, correctedTo, corrects, factLine, factsFor, followUp, itWhich, mixedAsk } from './lanes/follow';
/** " You can remove it in Memory." when the app has a screen for what it keeps; nothing when it has none. */
export declare const NOT_KIND: RegExp;
/** A step's words: the app's label for its id, else the step's own `label` ("Talk as Pirate"), else its id. */
export declare const stepLabel: (s: WorkStep) => Promise<string>;
export declare const removeIt: (what: string) => string;
/** The words that name bricks and what they make: left out when looking for which files a request is about. */
/** "hi" alone, or an empty message: the host's own words (Host.words.hello), else a line that names no app. */
export declare const HELLO = "Hi. What can I help with?";
export declare const hello: () => Promise<string>;
/** "what did I tell you" with nothing told: the host's own words (Host.words.nothingTold), else MindBot's. */
export declare const NOTHING_TOLD = "Nothing yet. Tell me your name, something to remember, or a date.";
/** The app's own name as a pattern for a regular expression ("PDFBrick", spaces as any space), or one that never
 *  matches when the host names none. */
export declare const appName: () => string;
export { NO_INDEX } from './assemble';
export declare const NOT_FOUND = "I couldn't find that in your files.";
export declare const cite: (p: {
    path: string;
    name: string;
    where: string;
    page?: number;
    modified?: number;
}) => Cite;
/** Ask's reply to a message. First what is about you, not your files, in Ask's one voice (talk.ts, voice.ts): a crisis,
 *  what you tell it ("call me Adeeb", "on Oct 22 wish me…", "when a file is done say…"), small talk and feelings, what
 *  it learned from your files. Then the answer, with a greeting back or a kind word before it when the message had one. */
export declare const LAST_FROM = "chat.from", LAST_CITES = "chat.cites", LAST_CALC = "chat.calc", TOPIC = "chat.topic", WIPE = "chat.wipe";
export declare const sess: {
    get: (k: string) => string | null;
    set: (k: string, v: string) => void;
};
export declare const FILES_WAIT_MS = 4000;
export declare function indexedFiles(src: Sources): Promise<number>;
/** The whole question a turn was read as, from its steps (a follow-up or a correction made whole), or undefined. */
export declare const readAs: (why: string[]) => string | undefined;
export declare function respond(text: string, given: Sources): Promise<Reply>;
export declare function respondGuarded(text: string, given: Sources): Promise<Reply>;
export declare const FIXING: RegExp;
/** A message of one made-up word: a single letter, or letters with no vowel, a long run of consonants, or a row of
 *  the keyboard ("asdf", "qwerty", "zxcvb"). */
export declare function gibberish(text: string): boolean;
export declare const toYou: (x: string) => string;
export declare const MODEL_WAIT = 180000;
export declare const waited: (src: Sources, late?: () => void) => Sources['ask'];
export declare function thread(): Msg[];
/** Kept under its budget (memory.ts): the oldest messages go first. */
export declare function keep(l: Msg[]): void;
export declare function clearThread(): void;
