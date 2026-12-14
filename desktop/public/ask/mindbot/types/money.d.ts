import { type MoneyQuestion, type MoneySaid } from './host';
export type { MoneyQuestion, MoneySaid };
export interface Amount {
    minor: number;
    currency: string | null;
    said: string;
}
/** Every amount in the text, as written, in the order written. A bare number with no currency and no scale ("3 times")
 *  is not an amount. */
export declare function amountsIn(text: string): Amount[];
export declare const amountOf: (text: string) => Amount | null;
export interface Period {
    from: Date; /** exclusive */
    to: Date;
    said: string;
}
/** The stretch of time a question names, counted on this device's clock. Null when it names none. A stretch that is
 *  going on ("this week", "this month", "this year") ends today when the question looks back (what was spent) and at
 *  its end when it looks ahead (what is due, a goal): `ahead`. Two stretches: a month and its year are one ("in March
 *  last year"); others are both kept, as the stretch from the first to the last ("last month and this month"). */
export declare function periodOf(text: string, now: Date, ahead?: boolean): Period | null;
/** A question about the person's own money, read into its parts. Null when it isn't one. In an app that gives money(),
 *  a money question is the person's own unless it is about someone else (whose.ts: "the average Canadian"). */
export declare function moneyQuestion(text: string, now: Date): MoneyQuestion | null;
/** An answer in MindBot's shape: the short answer first, then why, in at most three short lines. */
export declare function moneyWords(s: MoneySaid): string;
/** The person's own money question, answered by the app. Null when it isn't one, or the app has no money part. */
export declare function moneyAnswer(text: string, now: Date): Promise<string | null>;
/** "what is the TFSA limit for 2026", "RRSP max 2025": a listed yearly figure, with its year and source. Room left
 *  ("how much TFSA room do I have") is the person's own and goes to the app. A year after the one the figures were
 *  checked in is said to be set ahead; a rule fixed in law is told for a year only from when it began. */
export declare function ruleAnswer(text: string, now: Date): Promise<string | null>;
