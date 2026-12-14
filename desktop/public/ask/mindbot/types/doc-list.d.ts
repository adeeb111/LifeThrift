/** Marks a list as every file there is; returns it. */
export declare function wholeList<T extends object>(docs: T[]): T[];
/** Whether this list was marked as every file there is. */
export declare const isWhole: (docs: readonly object[]) => boolean;
/** The same list with what is not a file taken out (packs): whole when the list was. */
export declare function filesOf<T extends {
    path: string;
}>(docs: T[], keep: (d: T) => boolean): T[];
