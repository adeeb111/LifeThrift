import type { Reply } from './chat';
/** What a reply says, as text. Kinds with nothing to say (a tool list, a tips card) give a short line naming them. */
export declare function replyText(r: Reply): string;
