/** Counts a choice made in a tool's form. */
export declare function chose(tool: string, field: string, value: string): void;
/** Your usual choice for a field: picked at least 3 times and at least two times in three, and not the default already. */
export declare function usual(tool: string, field: string, fallback: string): string | null;
/** Forgets every usual choice ("Start fresh" in Memory). */
export declare function forgetUsual(): void;
/** Every usual choice learned now: the tool, the option and the choice. */
export declare function usualList(): {
    tool: string;
    field: string;
    value: string;
}[];
