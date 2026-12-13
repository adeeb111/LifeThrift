import type { Doc } from './find';
export interface Side {
    label: string;
    total: number;
    currency: string;
    files: {
        path: string;
        name: string;
        where: string;
        page?: number;
        amount: string;
    }[]; /** files left out: no total read, or (`other` of them) a total in another currency */
    without: number;
    other?: number;
}
export interface Comparison {
    left: Side;
    right: Side;
    changes: {
        name: string;
        delta: number;
    }[];
    currency: string;
}
/** The message is one comparison and nothing more: a second question after it is answered on its own. */
export declare const onlyCompares: (text: string) => boolean;
/** The two sides of a comparison, each completed with what they share ("December invoices" and "November" → the
 *  November invoices). null: the text compares nothing. */
export declare function sidesOf(text: string): [string, string] | null;
export declare function compare(text: string, docs: Doc[], now?: Date): Comparison | null;
