import type { Stage } from '../runtime';
import type { CompiledRule } from '../reason';
/** Tests: answer with these verified rules instead of the file (undefined goes back to the file). */
export declare function useRules(file: {
    packages?: Record<string, string>;
    disjoint?: [string, string][];
    rules: CompiledRule[];
} | undefined): void;
export declare const stage: Stage;
