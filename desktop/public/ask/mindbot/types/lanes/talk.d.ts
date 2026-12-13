import type { Reply } from '../chat';
/** The reply to a greeting and nothing else: back after a while, once, how something you told Ask went (thread.ts);
 *  else the app's own hello, when it gives one and you gave Ask none of your own for it; else a hello back. */
export declare function greetBack(t: string, gap: number, T: typeof import('../talk'), V: typeof import('../voice'), Th: typeof import('../thread'), note: (x: string) => void): Reply;
/** A greeting and nothing else, answered; null for anything else (or with small talk off) */
export declare function greetingLane(text: string, whole: boolean, note: (x: string) => void): Promise<Reply | null>;
