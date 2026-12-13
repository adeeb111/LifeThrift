/** The formula a message asks for, or null when it is not a sum. */
export declare function formulaOf(text: string): string | null;
/** Whether a message is a sum by its shape: numbers with operators or maths words and nothing else ("2 + 3 x 4 = ?",
 *  "what's 7 \u00f7 0.5", "17 mod 5"), whether or not formulaOf can read it. Such a message is never searched for in files. */
export declare function sumShaped(text: string): boolean;
/** The formula worked out at once: by the host's spreadsheet engine when it answers at once, else by MindBot's own. */
export declare const calculate: (formula: string) => string | null;
/** The same, waiting for a host that answers with a promise (an app running MindBot in a worker). */
export declare const calculateAsync: (formula: string) => Promise<string | null>;
/** "is 0.8 bigger than 0.75?", "which is larger, 0.7 or 0.65?", "is -3 less than -5?": two numbers compared, exactly
 *  (decimals by their value, not their length). Null when the message isn't that. */
export declare function compareNumbers(text: string): string | null;
