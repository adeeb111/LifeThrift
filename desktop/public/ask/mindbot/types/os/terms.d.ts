/** [names it goes by, what it is] */
export declare const TERMS: [string[], string][];
/** "what is a subnet", "define DNS", "explain swap", "what does MTU mean": its meaning, or null. */
export declare function term(text: string): {
    text: string;
    note: string;
} | null;
