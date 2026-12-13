export interface Standing {
    rule: string;
    at: number;
    src: 'you';
}
export declare const standingRules: () => Standing[];
/** A message about your standing rules: kept, listed or forgotten. Null when it isn't one. */
export declare function standingTurn(text: string, now?: number): string | null;
