/** What counts as private, in the order a reply is checked for it (private.ts uses the same list). */
export declare const PRIVATE_KINDS: string[];
/** The answer, or null when the question isn't one of these. */
export declare function coreAnswer(text: string, note?: (s: string) => void): string | null;
