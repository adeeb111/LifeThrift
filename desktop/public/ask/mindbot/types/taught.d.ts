export interface Taught {
    q: string;
    a: string;
    at: number;
}
export declare const SELF = "I'm MindBot. I talk, remember what you tell me, and answer from your files, saying where each answer came from. No AI model: everything stays on this device.";
export declare const selfText: () => Promise<string>;
export declare const CAN = "I can chat, remember what you tell me (your name, your people, facts about you), answer from files you add and say where the answer came from, work out sums and dates, and say plainly when I don't know. Teach me anything: \"when I ask X, say Y\".";
export declare const canText: () => Promise<string>;
export declare const canQuestion: (text: string) => boolean;
export declare const TEACH_HINT = "I still can't answer that. To teach me, say: when I ask that, say \u2026 (your answer).";
export declare const TAUGHT_WHICH = "Which question? Say: when I ask \"\u2026\", say \u2026 (your answer).";
export declare const TAUGHT_SECRET = "I don't keep numbers, emails or passwords in a taught answer. Say it without them.";
export declare const TAUGHT_COMMAND = "That one is something I do, not a question I answer, so I won't keep an answer for it. Say it any time and I'll do it.";
/** A message that asks MindBot to do something with what it keeps ("forget my name", "remember …", "call me …", "stop
 *  reading my files", "undo"): never answered with a taught answer, and no answer is taught for it, so a taught line can
 *  never stand in for the forget (or keep) itself. */
export declare const memoryCommand: (text: string) => boolean;
export declare const TAUGHT_FULL = "Your taught answers are full. Remove some in Memory first.";
export declare const selfQuestion: (text: string, attached: number) => boolean;
/** The same question, worded nearly the same: at least 80% of the words in common, and the same negation (with what it
 *  is a no of), the same numbers and names, the same words in the same order, and no word of a state that the other
 *  lacks ("is John allowed" is not "is John not allowed", "does sam manage omar" is not "does omar manage sam", "when
 *  the red light is on" is not "...is off": H2-32, H3-31, T9-13). */
export declare function sameQuestion(a: string, b: string): boolean;
/** "When I ask that, say PDFBrick" (that: the question before), "if I ask "who made this", say Adeeb". */
export declare function answerTeaching(text: string, prev?: string): {
    q: string;
    a: string;
} | {
    which: true;
} | {
    command: true;
} | null;
export declare const taughtAnswers: () => Taught[];
/** Keeps it (replacing an answer for the same question). False when the answers are full. */
export declare function keepAnswer(q: string, a: string): boolean;
export declare function forgetAnswer(q: string): void;
export declare const taughtFor: (text: string) => Taught | null;
/** "say PDFBrick", "tell me about this app": an answer that is the app itself, said from its own description. */
export declare const namesApp: (a: string) => boolean;
export declare function againUnanswered(text: string): boolean;
