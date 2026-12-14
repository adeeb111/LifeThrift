/** term → [plain meaning, other names people use]. Kept short: one or two sentences each. */
export declare const TERMS: Record<string, [string, string[]]>;
export declare const TERM_CLASHES: string[];
/** The term a word or phrase names, or null. */
export declare const termOf: (w: string) => string | null;
/** Well-known ports (IANA registry): service → [port(s), protocol, what it is]. */
export declare const PORTS: [string, string, string, string][];
/** An answer from this knowledge, or null when the text isn't asking for it. */
export declare function knowAnswer(text: string, note?: (s: string) => void): string | null;
