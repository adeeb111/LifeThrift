export interface Pending {
    kind: 'last';
    what: string;
}
export declare const YES: RegExp;
export declare const NO: RegExp;
/** A delete waiting for a yes, or null */
export declare function pending(): Pending | null;
/** Waits for a yes before deleting this */
export declare function askFirst(p: Pending): void;
export declare function settle(): void;
/** A request to forget or delete that names nothing: "forget it", "delete that", "scratch what I just said" */
export declare const UNNAMED: RegExp;
