export type Value = {
    kind: 'money';
    n: number;
    cur: string;
} | {
    kind: 'number';
    n: number;
    unit?: string;
} | {
    kind: 'date';
    t: number;
};
export interface Fact {
    /** the label, as words ("monthly rent") */
    field: string;
    value: Value;
    /** the text of the value as the file has it ("-$200.00") */
    raw: string;
    /** the line or sentence the fact is in, for showing and quoting */
    line: string;
    /** a cell of a table: its row's label and its column's heading ("Income tax", "YTD") */
    table?: {
        row: string;
        col: string; /** the row's place in its table: two rows with the same label stay two */
        r?: number;
    };
    /** what the sentence makes it depend on ("subject to the landlord's written approval") */
    conditions?: string[];
}
/** A number as a document writes it, with its sign: "1,234.56", "1.234,56", "1 234,56", "1'234.56", "-200", "\u2212200",
 *  "(200.00)" (an accountant's minus). Null when it is not one number. */
export declare function readNumber(raw: string): number | null;
/** The amounts of money in a text, with sign and currency, and where each is. */
export declare function moneyIn(text: string): {
    n: number;
    cur: string;
    raw: string;
    at: number;
    end: number;
}[];
/** The plain numbers in a text that are not money, dates or parts of names ("INV-10", "Q3"), with their sign. */
export declare function numbersIn(text: string): {
    n: number;
    raw: string;
    at: number;
}[];
/** The words of a label or a question as they are compared: lower case, plurals and stop words dropped. */
export declare function fieldWords(s: string): string[];
/** The facts in a text: each value with the label in front of it. Values with no label are left out (they are still
 *  numbers in the file, and the number check still sees them). */
export declare function factsIn(text: string, now?: number): Fact[];
export declare function tableFacts(text: string): Fact[];
/** The numbers and amounts in a text that another version of it must keep (dates count as their numbers, so "June 30,
 *  2028" and "30 juin 2028" agree). What changed between two versions: in one and not the other, each as written. */
export declare function numbersChanged(before: string, after: string): {
    gone: string[];
    added: string[];
};
/** The facts of one passage of a file, read once per version of it (path, date changed, size of the text). */
export declare function factsOfText(key: string, text: string): Fact[];
/** How well a fact's label fits what a question asks for (0: not at all, 1: every word of the label is asked). */
export declare function fieldFit(question: string, f: Fact): number;
/** Two values are the same: equal amounts in currencies that can be the same (a bare "$" can be CAD or USD; CAD is not
 *  USD), equal numbers with the same unit, the same day. */
export declare function sameValue(a: Value, b: Value): boolean;
/** What an answer says against what a file says: the same value, stated no more surely than the file states it. An
 *  answer's "USD 500" for the file's bare "$500" adds a currency the file does not give, so it is not confirmed. */
export declare function confirms(said: Value, file: Value): boolean;
export declare const curFits: (a: string, b: string) => boolean;
/** The values said in a text (an answer), each as money, a number or a date. */
export declare function valuesIn(text: string): {
    v: Value;
    raw: string;
}[];
/** The conditions a sentence puts on itself ("subject to the landlord's written approval"), each as its words. */
export declare function conditionsIn(sentence: string): string[];
/** A condition of the cited sentence that an answer leaves out: the answer restates the sentence (most of its words) but
 *  none of the condition's words. "You can terminate with 60 days' notice" drops "subject to the landlord's approval". */
export declare function droppedCondition(answer: string, cited: string[]): string | null;
/** Whether an answer's values are the ones the files give for what was asked. Each value must be in a cited passage
 *  with its sign and currency; and when a cited passage labels a value for what was asked ("monthly rent"), a value of
 *  that kind in the answer must be that one, not another field's ("security deposit"). `why` says what failed. */
export declare function factCheck(question: string, answer: string, cited: string[], /** "2 invoices": counts of sources */ sources?: number): {
    ok: boolean;
    why?: string;
};
/** The values the passages give for what a question asks, by field, with the passage each is in. Two different values
 *  for one field disagree, in one file or in two; equal values agree. */
export declare function conflict(question: string, lines: {
    text: string;
    path: string;
}[]): {
    field: string;
    values: {
        raw: string;
        path: string;
    }[];
} | null;
/** Each statement of an answer (one with three or more words that say something) is backed by a sentence of the cited
 *  lines: half its words or more are in one of them, and that sentence agrees on yes or no ("pets are allowed" against
 *  "pets are not allowed" fails). A statement the lines do not back is a claim the files do not make. */
export declare function claimsHold(answer: string, cited: string[]): {
    ok: boolean;
    why?: string;
};
export interface LineItem {
    item: string;
    qty: number;
    price: number;
    amount: number; /** quantity × price is the amount */
    ok: boolean;
}
/** An invoice's lines (a table with a quantity, a price and an amount column), each checked: quantity × price = amount. */
export declare function lineItems(text: string): LineItem[];
/** Whether an invoice's lines add up: each line's quantity × price, and the lines' sum against its subtotal (or its
 *  total when it shows no tax). Null when it has no lines to check. */
export declare function linesAddUp(text: string): {
    lines: LineItem[];
    sum: number;
    stated?: number;
    ok: boolean; /** full: the lines were checked against a stated subtotal or total; partial: each line checked, but nothing stated to check their sum against */
    verified: 'full' | 'partial' | 'failed';
    why?: string;
} | null;
