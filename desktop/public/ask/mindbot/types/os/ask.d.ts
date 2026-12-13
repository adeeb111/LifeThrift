type Out = {
    text: string;
    note: string;
} | null;
/** A question about what was pasted before: answered at once, before anything else. */
export declare function askPasted(raw: string): Out;
/** What a process, code, command, folder or word is, and how to do a task: general knowledge, so it is asked only
 *  once your files had nothing (chat.ts), the way MindBot's other knowledge is. */
export declare function askOs(raw: string): Out;
/** The kept routing table, for net/ask.ts. */
export declare function keptRoutes(): import("../net/ip").Route[] | undefined;
export {};
