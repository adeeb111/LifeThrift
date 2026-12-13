export type Truth = 'said' | 'inferred' | 'false' | 'unknown' | 'conflicting' | 'outdated';
/** The chain from `from` to `to` along directed links [a, b] (a -> b), shortest first, or null. */
export declare function path(links: [string, string][], from: string, to: string): string[] | null;
/** The same through links that go both ways. */
export declare const reach: (links: [string, string][], from: string, to: string) => string[] | null;
/** The total of amounts in one unit; null when they are in different units. */
export declare function total(xs: {
    v: number;
    unit: string;
}[]): {
    v: number;
    unit: string;
} | null;
