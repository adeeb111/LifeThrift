export interface Cache {
    name: string;
    bytes(): number;
    shed(): void;
    cap?(hi: number, lo: number): void;
}
export declare function registerCache(c: Cache): void;
/** bytes one cache holds (0 when its module was never loaded), or all of them */
export declare function cacheBytes(name?: string): number;
/** lets one cache go, or all of them together */
export declare function shedCache(name?: string): void;
/** caps a cache, now or when it loads */
export declare function capCache(name: string, hi: number, lo: number): void;
export declare function onTurnEnd(f: () => void): void;
export declare function turnEnded(): void;
