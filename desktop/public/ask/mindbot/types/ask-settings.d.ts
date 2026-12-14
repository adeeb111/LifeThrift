export interface AskSettings {
    /** Passages a model is given for one answer. */
    passages: 3 | 6 | 10;
    /** Messages of the chat a model is given, to follow the conversation (0: none). */
    history: 0 | 6;
    /** How long a model's answers are. */
    length: 'short' | 'normal' | 'long';
    /** Indexed folders Ask does not read (the search box still does). */
    skip: string[];
}
export declare function askSettings(): AskSettings;
/** Saves settings, in their one shape (what reads back is what was saved, review 1, T3-2). False when they hold for
 *  this session only (not written to this computer). */
export declare function setAskSettings(p: Partial<AskSettings>): boolean;
/** What a model is told about length, and the longest answer kept. */
export declare const LENGTH: Record<AskSettings['length'], {
    say: string;
    max: number;
}>;
