import { Reply } from '../chat';
/** What you told Ask, kept, and said back in a line you can undo. */
/** "forget everything", and the yes after it (its own function, compiled only when asked). */
export declare function wipeTurn(t: string, _Sd: typeof import('../said'), note: (s: string) => void): Promise<Reply | null>;
/** A question about someone of yours, asked by their name (its own function, compiled only when asked). */
export declare function namedTurn(t: string, Sd: typeof import('../said'), note: (s: string) => void): Promise<Reply | null>;
/** Your reminders, and your birthday, said back (its own function, compiled only when asked). */
export declare function remindersTurn(t: string, V: typeof import('../voice'), T: typeof import('../talk'), note: (s: string) => void): Reply | null;
export declare function toldAsk(ins: import('../voice').Instruction, T: typeof import('../talk'), V: typeof import('../voice'), Sd: typeof import('../said'), lessons?: {
    label: string;
}[]): Reply;
