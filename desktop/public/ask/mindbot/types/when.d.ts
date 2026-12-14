/** The order this PC writes a date's day and month in (03/04/2026): the month first where it comes before the day. */
export type Order = 'dmy' | 'mdy';
export declare function localOrder(): Order;
/** The month a word names, from 0: a month's name or the start of it ("mar", "sept", "march"), never another word that
 *  begins the same ("marathon", "junk", "decent", "mayo"). -1 when none. */
export declare const monthWord: (w: string) => number;
export interface Span {
    from: number;
    to: number;
    said: string;
}
/** The time a text names, if any, and the words that named it (to leave out when looking for what it is about). */
export declare function whenSaid(text: string, now?: Date, /** read as looking ahead, whatever the words */ forward?: boolean): Span | null;
/** Dates written in a text ("March 4, 2026", "4 March 2026", "2026-03-04", "03/04/2026", "03.04.2026", "4 mars 2026").
 *  A date written all in numbers is read in this PC's order, as Your Files reads it; a day that does not exist
 *  ("February 30") is no date. */
export declare function datesIn(text: string, order?: Order): number[];
/** True when a file is from that time: a date written in its first pages falls in it, or (with no date written) it
 *  last changed then. */
export declare function fromThen(span: Span, d: {
    modified?: number;
    units: {
        text: string;
    }[];
}): boolean;
/** A time of day or a day in a line ("leaves at 9", "7:15 pm", "noon", "on Fridays", "tomorrow"): enough to answer
 *  "when does the bus leave?", which asks for a time more often than a date. */
export declare function timeSaid(text: string): boolean;
