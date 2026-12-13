import { Reply, Sources } from '../chat';
export declare function answerFront(text: string, src: Sources, carry: {
    text: string;
    typed: string;
    followed?: [string, string];
}): Promise<Reply | null>;
