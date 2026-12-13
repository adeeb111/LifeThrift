export type TurnKind = 'talk' | 'sum' | 'tell' | 'ask' | 'command' | 'teach' | 'request' | 'problem' | 'reply';
/** What a question asks for: a sender, an amount, a date, a count, a place, a reason, a way, yes or no, or plain text */
export type Asks = 'who' | 'amount' | 'date' | 'count' | 'where' | 'why' | 'how' | 'yesno' | 'which' | 'text';
export interface TurnFrame {
    subject?: string;
    asks?: Asks;
    scope: 'one' | 'set' | 'none';
}
/** cheap: answered from what is at hand; normal: the usual lanes; deep: reasoning, research, every source */
export type Level = 0 | 1 | 2 | 3 | 4 | 5;
export interface Turn {
    text: string;
    kind: TurnKind;
    /** one test of "is it asked", for everyone */
    question: boolean;
    /** what it is beside its kind (a problem can be asked; a command can teach when it has a condition) */
    is: {
        greeting: boolean;
        problem: boolean;
        troubleAsked: boolean;
        teaches: boolean;
        command: boolean;
        request: boolean;
        sum: boolean;
    };
    /** the language, when plainly not English ('es', 'fr', ..., or a script: 'bn', 'ar', ...); null for English */
    lang: string | null;
    frame: TurnFrame;
    /** the question before, when this one follows on from it ("why?", "and the deposit?") */
    follows?: string;
    level: Level;
    risk: 'low' | 'high';
    /** a question MindBot asked and is waiting on ("which Sam?", "keep it?", "wipe everything?") */
    waiting?: 'which' | 'keep' | 'wipe' | 'confirm';
}
export declare function asks(text: string): boolean;
/** A yes-or-no question: it opens with a verb that asks */
export declare function yesNo(text: string): boolean;
/** The greeting a message opens with, and what follows it ("hi, what is the rent?") */
export declare function greetingOf(text: string): {
    word: string;
    rest: string;
} | null;
/** A greeting and nothing else ("hello", "hi there!") */
export declare function onlyGreeting(text: string): boolean;
/** A sentence that teaches (a condition, a cause, a rule for every one, an order to remember) */
export declare function teaches(text: string): boolean;
/** A problem said as a statement ("teams calls keep freezing", "my disk is full", "no internet but wifi says
 *  connected"): a request for help, never something to keep as a fact or a lesson. A sentence that teaches is not one. */
export declare function problem(text: string): boolean;
export declare function askedToDo(text: string): boolean;
/** A sum, said as one ("17 * 23", "what is 4 plus 9", "20% of 340") */
export declare function sumShaped(text: string): boolean;
/** The language a message is in when it is clearly not English and written in Latin letters ('es', 'fr', 'pt', 'de',
 *  'it'), else null. Clear means most of its words: one borrowed word is still English. */
export declare function notEnglish(text: string): string | null;
/** The message's language by its script, or by its words when written in Latin letters; null for English */
export declare function languageOf(text: string): string | null;
/** What is asked, about what, of one or of a set */
export declare function frameOf(text: string, question?: boolean): TurnFrame;
/** The turn record for a message. `ctx` holds the question before and what MindBot is waiting on. */
export declare function triage(text: string, ctx?: {
    prev?: string;
    waiting?: Turn['waiting'];
}): Turn;
/** Starts a turn: reads it once, for every module to read back with turnNow() */
export declare function beginTurn(text: string, ctx?: {
    prev?: string;
    waiting?: Turn['waiting'];
}): Turn;
/** The turn being answered, or a reading of this text when no turn is open (a test calling a module directly) */
export declare function turnNow(text?: string): Turn;
/** The one gate for keeping something lasting (docs/ARCHITECTURE.md G): only telling and teaching keep. A turn that
 *  is small talk, a sum, a question, a problem or a request keeps nothing; a command keeps only when it is about you
 *  ("call me Sam", "set my birthday to Oct 22"). Outside a turn (an app or a test calling a store) it is the caller's
 *  word. What is already known is the store's to merge (one fact kept once). */
export declare function mayKeep(text?: string): boolean;
export declare function endTurn(): void;
export declare const WAITING_KEYS: Partial<Record<NonNullable<Turn['waiting']>, string>>;
