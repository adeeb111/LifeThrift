export interface Hang {
    lateMs: number;
    doing: string;
    at: number;
}
/** Where a hold is told (the host's onHang); undefined stops telling. */
export declare function onHang(f: ((h: Hang) => void) | undefined): void;
/** MindBot starts something that may take a while: watched until the returned end() is called. `tell`: where a hold
 *  during it is told (else the page-wide onHang). Never throws. */
export declare function busy(what: string, tell?: (h: Hang) => void): () => void;
/** What MindBot is doing now, for the host's hang log ("answering", "indexing C:\…"). */
export declare const doingNow: () => string;
