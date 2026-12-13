export interface Meaning {
    embed(text: string): Float32Array;
    dims: number;
}
interface Tok {
    vocab: Map<string, number>;
    unk: number | undefined;
    prefix: string;
    lower: boolean;
    accents: boolean;
    most: number;
}
export declare function tokenizer(json: unknown): Tok;
/** Text to word-piece ids: cleaned, lower case and without accents (as the model was made), split at spaces and
 *  punctuation, each word into the longest pieces the model knows. Unknown words are left out. */
export declare function pieces(t: Tok, text: string, most?: number): number[];
/** The model from its two files. Newer models may weigh each piece, or share rows between pieces (a "mapping"). */
export declare function loadMeaning(tokenizerJson: unknown, safetensors: Uint8Array): Meaning;
/** How alike two meanings are: 1 the same, 0 unrelated (both have length one). */
export declare function alike(a: Float32Array, b: Float32Array): number;
export declare const meaningReady: () => Promise<boolean>;
/** The model, read once and kept while the app is open; null when it is not on this PC. */
export declare function meaning(): Promise<Meaning | null>;
export declare const EXAMPLES: Record<'ask' | 'find' | 'act' | 'hello' | 'help', string[]>;
/** The intent whose example is nearest in meaning, and how near (0 to 1). */
export declare function nearestIntent(m: Meaning, text: string): {
    intent: keyof typeof EXAMPLES;
    score: number;
};
export {};
