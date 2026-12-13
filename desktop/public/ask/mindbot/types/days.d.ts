export interface Day {
    day: Date;
    said: string;
    how?: string;
    part?: string;
}
/** The day a phrase names, or null. */
export declare function dayOf(text: string, now?: Date): Day | null;
/** "What was the date last Tuesday?", "when is next Friday?", "what day is it in two weeks?": the answer, or null. */
export declare function dayAnswer(text: string, now?: Date): string | null;
