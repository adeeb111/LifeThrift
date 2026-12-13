export type Verdict = 'c' | 's' | 'r' | 'a';
/** name (lower case, no .exe): [what it is, verdict, where it belongs when it matters] */
export declare const WIN_PROCS: Record<string, [string, Verdict, string?]>;
/** Families known by how the name starts: vendor drivers and tools that ship many small processes. */
export declare const WIN_FAMILIES: [RegExp, string, Verdict][];
/** Names that copy a system process with a letter changed: common in malware. */
export declare const LOOKALIKES: Record<string, string>;
/** service short name: [display name, what it does, safe to stop?] */
export declare const WIN_SERVICES: Record<string, [string, string, boolean]>;
/** command: what it does */
export declare const WIN_COMMANDS: Record<string, string>;
/** Well-known places: [where, what it is] */
export declare const WIN_PATHS: [RegExp, string][];
/** "how do I …" on Windows: [words that ask it, the answer] */
export declare const WIN_HOWTO: [RegExp, string][];
