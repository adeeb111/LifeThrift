/** A number as written, with its sign: "1,234.56", "1.234,56", "1 234,56", "1'234.56", "-200", "−200", "(200.00)"
 *  (an accountant's minus), ".5". Null when it is not clearly one number ("1,2,3", "1,234,56"). */
export declare function readNumber(raw: string): number | null;
/** Each run of number words in the text, with where it is and its value: "twenty one plus three" has 21 and 3; "one two"
 *  is two numbers, never 12. A run is read by the grammar of English numbers, so words that cannot go on one number
 *  start a new one. */
export declare function numberWordsIn(text: string): {
    n: number;
    at: number;
    end: number;
    said: string;
}[];
/** The text with each run of number words written in digits: "twenty one plus three" is "21 plus 3". */
export declare function wordsToDigits(text: string): string;
/** A whole phrase as a number: "13", "thirteen", "a hundred". Null when it is not one number. */
export declare function numberOf(s: string): number | null;
export declare const CODES = "USD|CAD|EUR|GBP|BDT|INR|AUD|NZD|JPY|CNY|CHF|SEK|NOK|DKK|PKR|AED|SAR|SGD|HKD|MXN|BRL|ZAR";
/** A currency as a code: "C$" CAD, "Tk" BDT, "euros" EUR, "$" stays "$". */
export declare const curOf: (c: string) => string;
/** How a currency code is shown before a figure: CAD "CA$", EUR "€", BDT "৳"; "$" stays "$". */
export declare const curSign: (code: string) => string;
/** A currency as shown back to its code: "CA$" CAD, "\u20ac" EUR; "$" stays "$". */
export declare const codeOf: (shown: string) => string;
export interface MoneyAt {
    n: number;
    cur: string;
    raw: string;
    at: number;
    end: number;
}
/** The amounts of money in a text, with sign, currency and scale, and where each is. `loose` also reads "20 pounds" as
 *  money (for a question that is about money). */
export declare function moneyIn(text: string, loose?: boolean): MoneyAt[];
