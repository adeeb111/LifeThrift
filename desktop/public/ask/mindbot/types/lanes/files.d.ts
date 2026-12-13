import { Reply, Sources } from '../chat';
export declare const DOING: Set<string>;
export declare const SUMMING: Set<string>;
export declare function answerTo(text: string, src: Sources): Promise<Reply>;
/** Says Linux or the terminal, and not of a file or a thing of the person's own ("our Linux invoice"). */
/** A question about commands: it says so, or names an everyday command. */
export declare const EVERYDAY_WORDS: string[];
