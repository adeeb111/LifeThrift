/** A request to have something explained: answered step by step. */
export declare const wantsSteps: (q: string) => boolean;
/** The question inside a request to explain: "explain how to merge PDFs" asks "how to merge PDFs" (the asking words are
 *  not words to look for). */
export declare const withoutLead: (q: string) => string;
/** "next", "go on", "continue": the next step of the explanation on screen. */
export declare const asksNext: (q: string) => boolean;
/** The steps of a text: its list items when it has them, else its sentences (a short one joined to the next), at most
 *  `max`; null when there is only one step (then it is just the answer). */
export declare function stepsOf(text: string, max?: number): string[] | null;
