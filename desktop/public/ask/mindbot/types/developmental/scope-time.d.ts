import type { Interval, Scope } from '../contracts.js';
/** A date as people write it: 2019-03-02, March 2019, 2 March 2019, March 2, 2019, 2019. */
export declare const DATE_RX = "(?:\\d{4}-\\d{2}-\\d{2}|\\d{1,2}\\s+(?:jan(?:uary)?|feb(?:ruary)?|mar(?:ch)?|apr(?:il)?|may|june?|july?|aug(?:ust)?|sep(?:t(?:ember)?)?|oct(?:ober)?|nov(?:ember)?|dec(?:ember)?)\\s+\\d{4}|(?:jan(?:uary)?|feb(?:ruary)?|mar(?:ch)?|apr(?:il)?|may|june?|july?|aug(?:ust)?|sep(?:t(?:ember)?)?|oct(?:ober)?|nov(?:ember)?|dec(?:ember)?)\\s+\\d{1,2},?\\s+\\d{4}|(?:jan(?:uary)?|feb(?:ruary)?|mar(?:ch)?|apr(?:il)?|may|june?|july?|aug(?:ust)?|sep(?:t(?:ember)?)?|oct(?:ober)?|nov(?:ember)?|dec(?:ember)?)\\s+\\d{4}|\\d{4})";
/** Whether a string is a real calendar date written YYYY-MM-DD. */
export declare function isDate(s: unknown): s is string;
/** The first and last day a written date covers ("2019" covers the whole year), or null when it is not a date. */
export declare function dateSpan(text: string): {
    from: string;
    to: string;
} | null;
/** An interval that holds together: real dates, at least one end, and the start not after the end. */
export declare function validInterval(i: unknown): i is Interval;
/** The time a sentence names, as an interval, and the words that named it; null when it names none or the dates do
 *  not hold together ("from 2022 to 2019"). */
export declare function parseInterval(text: string): {
    interval: Interval;
    said: string;
} | null;
/** An older `when` string read as an interval when it can be; otherwise null (the words stay as they were). */
export declare function intervalOf(when: string | undefined): Interval | null;
/** Where today falls against an interval: before it starts, during it, or after it ended. */
export declare function relation(i: Interval, today: string): 'before' | 'during' | 'after';
export declare const today: (now: Date) => string;
/** An interval in words, as precise as it was said: "from 2019 to 2022", "since March 2020", "in 2025". */
export declare function intervalWords(i: Interval): string;
/** A scope as its parts. An object is checked (strings, short); a string is read: "org:Acme; place:Ottawa",
 *  "at Acme in Ottawa", "project Atlas"; what cannot be read stays as `text`, so an older scope string ("pdfbrick")
 *  keeps its meaning. undefined when there is nothing. */
export declare function parseScope(input: string | Scope | undefined | null): Scope | undefined;
/** A scope as one string for the older `scope` field: just the text when that is all there is (so an older scope
 *  string comes back unchanged), otherwise "org:Acme;place:Ottawa". parseScope reads it back the same. */
export declare function scopeString(scope: Scope | undefined): string | undefined;
