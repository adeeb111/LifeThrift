import type { Doc } from './find';
import { type Span } from './when';
export type Kind = 'invoice' | 'receipt' | 'quote' | 'contract' | 'cv' | 'statement' | 'report' | 'form' | 'letter' | 'slides' | 'spreadsheet' | 'other';
export interface Amount {
    value: number;
    currency: string;
    where: string;
    page?: number;
}
/** What is known of a document's payment: never assumed from a total. */
export type Status = 'quote' | 'paid' | 'partly' | 'unpaid' | 'cancelled' | 'refunded' | 'unknown';
export interface Facts {
    status?: Status;
    kind: Kind;
    dates: number[]; /** what the document bills (its total; the amount due when it gives no total) */
    total?: Amount; /** what is still owed on it ("Balance due: CAD 0.00" is a fact: nothing is owed), when it says */
    owed?: Amount;
    parties: string[];
    ids: string[];
    due?: number;
}
/** What an amount is worth, however it is grouped: 1,234.50, 1,23,456.00, 1 234,50, 1.234,56. */
export declare function money(s: string, /** a currency is written with it: a dot before three digits groups ("EUR 1.234") */ withCurrency?: boolean): number;
export declare function kindOf(d: Doc): Kind;
/** A file's facts, worked out once while it is unchanged. */
export declare function factsOf(d: Doc): Facts;
/** A name as it is compared: "Acme Supplies Ltd." and "ACME SUPPLIES" are one company. */
export declare const sameName: (s: string) => string;
/** The names that appear in more than one file, each with its files: what links documents together. */
export declare function linked(docs: Doc[]): Map<string, {
    name: string;
    files: Doc[];
}>;
export interface Ask {
    kind?: Kind;
    party?: string;
    over?: number;
    under?: number; /** "at least", "at most": the figure itself fits */
    overIncl?: boolean;
    underIncl?: boolean;
    span?: Span | null;
    sum: boolean; /** asks what is still owed, not what was billed */
    owed?: boolean;
}
/** "all invoices from Acme over $500", "how much did we pay Acme in March", "contracts that end this year": what to
 *  filter by, or null when the question is not about kinds, names or amounts. */
export declare function askOf(text: string, docs: Doc[], now?: Date, /** words that say what to do, not which files */ doing?: (w: string) => boolean): Ask | null;
/** The words of a question about kinds, names and amounts that say something else. */
export declare function restOf(text: string, party: string | undefined, span: Span | null): string[];
/** Invoices that a receipt shows were paid: the same party (the whole name, not its first word), the same currency and
 *  amount, a receipt dated from a day before the invoice to a year after it (an undated one never matches by amount),
 *  the nearest such. A refund receipt pays nothing. A bill alone is never a payment. */
export declare function settledBy(rows: {
    d: Doc;
    f: Facts;
}[], docs: Doc[]): Map<Doc, Doc>;
/** The files that fit, with their facts. */
export declare function filterBy(a: Ask, docs: Doc[]): {
    d: Doc;
    f: Facts;
}[];
/** The sum of the files' totals, by currency, worked out by code; files without a total are named, not guessed. */
export declare function totals(rows: {
    d: Doc;
    f: Facts;
}[], owed?: boolean): {
    byCurrency: [string, number][];
    counted: {
        d: Doc;
        a: Amount;
    }[];
    without: Doc[];
    twice: Doc[]; /** asked what is owed: files with no balance line, so their total is counted */
    noBalance: Doc[];
};
export declare const KIND_LABEL: Record<Kind, string>;
export declare const showMoney: (a: {
    value: number;
    currency: string;
}) => string;
/** What a file is, apart from which version of it: "Lease v2 FINAL (1).pdf" and "lease-2026-03-01.pdf" are both "lease". */
export declare function versionKey(name: string): string;
export type Op = 'rank' | 'count' | 'avg' | 'max' | 'min' | 'unpaid' | 'due';
export interface Plan {
    op: Op; /** what is added up: what was paid (receipts, paid and partly paid invoices) or what was billed */
    basis: 'paid' | 'billed'; /** most or least, for a ranking */
    least?: boolean;
    kind?: Kind;
    party?: string;
    span: Span | null;
    steps: string[];
}
/** A question about the files' facts that takes more than one step, worked out as steps (filter, group, add up, rank),
 *  or null. "Which company did we pay the most this year?", "how many invoices from Acme?", "the average invoice",
 *  "the biggest receipt", "which invoices are unpaid?", "what is due this month?". */
export declare function planOf(text: string, docs: Doc[], now?: Date): Plan | null;
export interface Ranked {
    label: string;
    value: number;
    currency: string;
    files: {
        d: Doc;
        a?: Amount;
    }[];
}
/** A plan carried out on the files: the rows to show (a group or a file each, with its number), worked out in code. */
export declare function runPlan(p: Plan, docs: Doc[]): Ranked[] & {
    unknown?: Doc[];
};
