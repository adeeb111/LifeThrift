import type { Read } from './paste';
type Out = {
    text: string;
    note: string;
} | null;
/** Answer a question about the process list in r, or null when the question is about something else. */
export declare function askProcs(raw: string, r: Read): Out;
/** Processes worth a look: names that imitate Windows ones, and remote-control tools, each said once. */
export declare function oddProcs(r: Read): string;
/** A question about the facts a paste gave (free, uname, os-release, systeminfo, ping, an error), or null. */
export declare function askFacts(raw: string, r: Read): Out;
export {};
