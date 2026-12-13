import type { AppFeature } from './host';
export interface MapHit {
    said: string;
    feature: string;
    how: 'name' | 'aka' | 'word';
}
/** The features a question names, in the order they appear. */
export declare function findFeatures(q: string, map: AppFeature[]): MapHit[];
/** The question with old names and people's words replaced by the features' current names. */
export declare function toCurrentNames(q: string, map: AppFeature[]): {
    text: string;
    hits: MapHit[];
};
/** One plain line for the answer when the person used an old name: "Terminal is now called AdeeboShell." */
export declare function renamedNote(hits: MapHit[]): string | null;
