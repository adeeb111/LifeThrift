import { type Turn } from './turn';
export declare function waitingOn(): Turn['waiting'];
export declare function turnNo(): number;
export declare function nextTurnNo(): number;
/** Whether a question asked at turn `n` is answered by this message (the one right after it). */
export declare const answersNow: (n: unknown) => boolean;
/** Opens the turn record for a message: a whole message is counted, and what MindBot waits on is read. */
export declare function openTurn(text: string, prev?: string, whole?: boolean): Turn;
