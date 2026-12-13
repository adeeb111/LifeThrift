export interface Recalled {
    text: string;
    why: string;
}
/** Whether the text names someone or something you told MindBot of. */
export declare const namedIn: (text: string, now?: Date) => Promise<boolean>;
/** The answer to a question about what you told MindBot, or null when it is not one. */
export declare function recall(question: string, now?: Date): Promise<Recalled | null>;
