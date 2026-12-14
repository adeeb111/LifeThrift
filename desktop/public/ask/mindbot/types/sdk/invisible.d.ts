export type HiddenKind = 'zero-width' | 'direction' | 'tag';
export interface HiddenFound {
    kind: HiddenKind;
    at: number;
    code: number;
}
/** Every hidden character in the text, by position in code points. */
export declare function findInvisible(text: string): HiddenFound[];
/** The text without its hidden characters, how many went, and what a hidden tag run spelled (tags mirror ASCII). */
export declare function cleanInvisible(text: string): {
    text: string;
    removed: number;
    kinds: HiddenKind[];
    tagText?: string;
};
