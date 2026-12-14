import type { Scope, Interval } from './contracts';
import * as E from './developmental/entities.js';
/** At most this many of each are kept (the oldest facts go first). */
export declare const LIMITS: {
    entities: number;
    facts: number;
    merges: number;
    distinct: number;
};
/** Erases every named person and thing and every fact about them (purgeTold in forget-told.ts). */
export declare function purgeEntities(): void;
/** Whether any fact about a named person or thing is kept (the index only: nothing loaded). */
export declare const hasEntityFacts: () => boolean;
export declare function load(): E.Book;
interface Told {
    name: string;
    attrs?: Record<string, string>;
    /** "Rogers is my ISP": the relation, as said */
    yours?: string;
    /** said as a correction ("actually", "no wait"): it replaces what was said before, rather than following it */
    fix?: boolean;
    fact?: {
        rel: string;
        o: string;
        past?: boolean;
        scope?: Scope;
        interval?: Interval;
        when?: string;
    };
}
/** A statement about a named thing or person, or null. */
export declare function toldOf(text: string): Told | null;
/** One turn about named things, or null when the message is not one (the rest of Ask answers it). */
export declare function entityTurn(text: string, now?: Date): {
    text: string;
    note: string;
} | null;
/** Whether a question about which one you meant waits for your answer (the next message is read as one). */
export declare const waiting: () => boolean;
/** "my ISP is Rogers" kept the usual way (said.ts): the name is noted as yours, when it is clearly one thing. */
export declare function noteYours(rel: string, name: string): void;
/** The facts kept about named people and things ("Mia lives in Ottawa", "Sam worked at Acme from 2019 to 2022"),
 *  with the name each is about, for an app's Memory screen (my-mind.ts). */
export declare function entityFacts(): {
    id: string;
    name: string;
    rel: string;
    o: string;
    at: number;
    when?: string;
}[];
/** The facts about named people and things, for recall.ts: each with its words in the tense today gives it, and
 *  whether it held in a given year (true when it has no dates: said as holding now). */
export declare function recallFacts(now: Date): {
    name: string;
    rel: string;
    o: string;
    past: boolean;
    dated: boolean;
    text: string;
    inYear(y: number): boolean;
    nowHolds: boolean;
}[];
/** Forgets named people and things whole (review 1, H2-5): every entity `hit` takes, with what identifies it, how it is
 *  yours, every fact about it and every merge or "kept apart" that names it. How many entities went. */
export declare function forgetEntities(hit: (name: string) => boolean): number;
/** Takes one such fact away, or puts another value in its place; false when it is not kept. */
export declare function changeEntityFact(id: string, o: string | null): boolean;
export {};
