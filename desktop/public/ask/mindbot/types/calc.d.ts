export { sumShaped } from './turn';
/** The money a sum is in: its currency as shown ("$", "€", "CA$"), 'mixed' when it adds two currencies (never added
 *  without a rate), or null when it names none. */
export declare function moneyOfSum(text: string): {
    sign: string;
} | 'mixed' | null;
/** What a sum's answer rests on that is not exact: a month or a year converted is an average one. */
export declare function calcNote(formula: string): string | undefined;
/** The formula a message asks for, or null when it is not a sum. */
export declare function formulaOf(text: string): string | null;
/** The formula worked out at once: by the host's spreadsheet engine when it answers at once, else by MindBot's own. */
export declare const calculate: (formula: string) => string | null;
/** The same, waiting for a host that answers with a promise (an app running MindBot in a worker). */
export declare const calculateAsync: (formula: string) => Promise<string | null>;
/** "is 0.8 bigger than 0.75?", "which is larger, 0.7 or 0.65?", "is -3 less than -5?": two numbers compared, exactly
 *  (decimals by their value, not their length). Null when the message isn't that. */
export declare function compareNumbers(text: string): string | null;
