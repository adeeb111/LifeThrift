/** `new RegExp(source, flags)`, made once for each source and flags. */
export declare function rx(source: string, flags?: string): RegExp;
/** How many are kept (tests). */
export declare const rxKept: () => number;
