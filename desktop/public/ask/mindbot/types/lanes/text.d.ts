import type { Reply, Sources } from '../chat-types';
export declare function proofTurn(text: string): Promise<{
    reply: Reply;
    why: string;
} | null> | null;
export declare function pastedTurn(text: string, src: Sources): Promise<Reply | null>;
