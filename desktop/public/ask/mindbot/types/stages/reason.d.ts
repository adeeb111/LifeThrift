import type { Stage } from '../runtime';
import type { CompiledRule } from '../reason';
/** Whether rules checked on `checked` (package id to digest) no longer fit the packages installed. */
export declare function stale(checked: Record<string, string>, pins: {
    id: string;
    digest: string;
}[]): boolean;
/** Tests: answer with these verified rules instead of the file (undefined goes back to the file). */
export declare function useRules(file: {
    packages?: Record<string, string>;
    disjoint?: [string, string][];
    rules: CompiledRule[];
} | undefined): void;
export declare const stage: Stage;
