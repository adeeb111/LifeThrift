import type { Reply, Sources } from './chat';
/** One turn as a stage sees it: the message (already read to at most 4,000 characters) and the chat's sources. */
export interface Turn {
    text: string;
    src: Sources;
}
/** A stage: answers the turn, or null to let the next stage try. */
export interface Stage {
    id: string;
    answer(turn: Turn): Promise<Reply | null>;
}
/** The stage ids, in the order they are tried (tests; the "how did you get that" view). */
export declare const stageIds: () => string[];
/** Stages that threw, newest last (at most 20): what went wrong, for the "how did you get that" view and tests. */
export declare const failed: {
    id: string;
    at: number;
    error: string;
}[];
/** The first stage that answers the turn, with its id, or null when none does. */
export declare function answer(turn: Turn): Promise<{
    id: string;
    reply: Reply;
} | null>;
