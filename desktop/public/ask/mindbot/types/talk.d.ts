export interface Talk {
    text: string;
    key: string;
}
/** A message about the files, a tool or a number is not small talk: "my table keeps breaking" is about the table. */
export declare function techy(text: string): boolean;
/** A sentence that teaches (a condition, a cause, a rule for every one, an order to remember): a lesson to keep. */
export declare function teaches(text: string): boolean;
/** A question, with or without its "?": it starts with a question word, a verb that asks ("is", "do", "can"...), or
 *  "any" / "anything" ("any errors on port 2"). Never kept as a lesson or a fact. One reading for every place that
 *  keeps (chat.ts, lessons.ts learn): two copies had drifted apart (Topogram pilot MB-T07). */
export declare function asks(text: string): boolean;
/** A problem said as a statement ("teams calls keep freezing", "my disk is full", "no internet but wifi says
 *  connected"): a request for help, never something to keep as a fact or a lesson. Read by how trouble is said, not by
 *  what has it; a sentence that teaches (a condition, a cause, a rule about every one) is not a problem report. */
export declare function problem(text: string): boolean;
export declare const SAY: Record<string, string[]>;
/** What Ask calls you: the name you gave it ("call me Adeeb"), or nothing. */
export declare const addr: () => string;
/** A line, with {addr} and {v} filled and a "{addr}" that is empty tidied away ("Hi, ." is "Hi."). */
export declare function fill(line: string, v?: string): string;
/** One of a moment's lines: your own words for it first ("when a file is done say Sorted"), else Ask's, never the same
 *  line twice in a row. */
export declare function pick(key: string, v?: string, rnd?: () => number): string;
/** The moment Ask last spoke a line for ("say it like ... instead" rewrites that one). */
export declare const lastKey: () => string | undefined;
/** "March 3", "3 Mar", "3rd of March", "3/10" (month first) as "03-03", or null when it is not a real day. */
export declare function mdOf(s: string): string | null;
export declare const sayDate: (md: string) => string;
/** A message in a crisis gets this, and only this: a person to reach now, by where you are. Never stored. */
export declare function crisis(text: string, locale?: string): string | null;
/** Someone saying they want to hurt another person: Ask does not help, says where help is, and keeps nothing. */
export declare function violence(text: string, locale?: string): string | null;
/** Leaving a partner, parents, a job, everything: a big decision Ask does not weigh in on. It says so kindly, points
 *  to people who can help, and keeps nothing. "Leave everything" also gets the crisis line. */
export declare function walkout(text: string, locale?: string): string | null;
/** Small talk: a line to say back, or null when the message is about the files (it goes on to be answered). What
 *  happens in your life (a birthday, an exam, a trip) is kept, so Ask can wish you on the day or ask how it went, once. */
export declare function reply(text: string, now?: Date): Talk | null;
/** What Ask costs and which languages it speaks: a fixed line, or null (T77-16). */
export declare function product(text: string): Talk | null;
/** "hi, what is the rent?": a short greeting back, and the rest of the message to answer. */
/** Whether a message is a greeting and nothing else ("hello", "hi there!"): what greeting() reads as one, without
 *  choosing a line. Readers of facts, names and instructions have nothing to read in it. */
export declare function onlyGreeting(text: string): boolean;
export declare function greeting(text: string): {
    line: string;
    rest: string;
} | null;
/** A question asked in frustration gets one kind line before the answer, at most once in 30 minutes. */
export declare function frustrated(text: string, now?: number): string | null;
/** Ask's first words of the day: a date you gave it, your birthday, how the exam went (asked once), or the time of day.
 *  The same all day: picked once, kept for the day. */
export declare function opener(now?: Date): string | null;
/** A date you gave Ask ("on Oct 22 wish me happy anniversary", "remind me Dec 26 I'm off to NYC"), for today. */
export declare function todayWords(now?: Date): string | null;
/** The words for a moment in the app ("a file is done", "nothing is found"): yours if you gave some, else null so the
 *  app shows its own. Facts come in through {v} and never change. */
export declare function moment(key: string, v?: string): string | null;
/** Ask's words for a moment: yours if you gave some, else Ask's own, or null when small talk is off. */
export declare function momentLine(key: string, v?: string): string | null;
