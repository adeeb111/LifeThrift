export type Act = 'thanks' | 'greet' | 'how' | 'bye' | 'joke' | 'praise' | 'who' | 'sorry' | 'bored' | 'frust' | 'cancel' | 'correct' | 'doubt' | 'clarify' | 'yes' | 'no';
/** The line the fixed patterns in talk.ts understand, for the kinds they already answer. */
export declare const CANON: Partial<Record<Act, string>>;
/** The kind of a short message and how sure (0 to 1), or null when it is not near enough to any. */
export declare function intentOf(text: string, near?: number): {
    act: Act;
    score: number;
} | null;
/** "thanks! now what's the total?": the thanks, and the question after it to answer. */
export declare function thanksFirst(text: string): {
    rest: string;
} | null;
