interface Shape {
    /** your last messages: words each, and whether casual (lowercase, chat words) */
    seen: {
        n: number;
        casual: boolean;
        bang: boolean;
    }[];
    short?: boolean;
    tone?: 'casual' | 'formal';
    swaps: [string, string][];
    banned: string[];
    weights: Record<string, number>;
    /** how you reacted to lines in this conversation (a laugh, thanks, a groan): counted with weights, kept for the
     *  session only, since a reaction is not something you told it to keep */
    felt?: Record<string, number>;
    last?: {
        line: string;
        at: number;
    };
    /** the lines Ask said lately, newest last, so a thumbs up or down on a reply finds the line it came from */
    recent?: string[];
    /** rated lines, oldest first; only the newest 500 keep their weight (a dropped line stays dropped) */
    rated?: string[];
}
export declare const resetStyle: () => void;
/** One of your messages, seen: how long, how casual, with "!" or not. */
export declare function observe(text: string): void;
/** How you write, from your last messages (null until there are 6 to go by). */
export declare function habits(s?: Shape): {
    words: number;
    terse: boolean;
    casual: boolean;
    calm: boolean;
} | null;
/** How you reacted to the line Ask just said: up for a laugh, praise or thanks, down for a groan. */
export declare function react(text: string, now?: number): void;
/** Which of a moment's lines to say: never one you banned or groaned at twice, more often one you liked, the shortest
 *  when you asked for short or write short yourself. */
export declare function choose(list: string[], rnd?: () => number): string;
/** Your thumbs up or down on one of Ask's replies: its line is chosen more after up, less after down, never again
 *  after two downs. The reply's text is matched to the line it was made from, before names were filled in. */
export declare function rate(reply: string, up: boolean): void;
/** Ask just said this line (what you say next is your reaction to it). */
export declare function said(line: string, now?: number): void;
/** One of Ask's lines in your shape: your words for things, your tone, calm when you never use "!". */
export declare function shape(line: string): string;
/** What you said to reshape Ask, done, with a line back; null when the message is not that. */
export declare function shapeCommand(text: string): string | null;
/** How Ask talks with you, in a line (Memory shows it). */
export declare function describe(s?: Shape): string | null;
type Shown = {
    kind: string;
    text?: string;
    cites?: unknown[];
};
export declare function nextSteps(asked: string, reply: Shown): string[];
export {};
