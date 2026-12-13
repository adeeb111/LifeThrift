import type { MindBotV2 } from "./v2.js";
export type SleepReport = {
    steps: string[];
    stopped?: string;
    restored: boolean;
    before: Measure;
    after: Measure;
    rehearsal: {
        matched: number;
        abstained: number;
        counterexamples: number;
    };
    benefit: {
        lexemes: number;
        facts: number;
        openGaps: number;
    };
    /** Claims checked by the mentor desk before they were promoted (when a `claims` step was given). */
    claims?: {
        accepted: number;
        rejected: number;
        pending: number;
    };
};
type Measure = {
    facts: number;
    lexemes: number;
    observations: number;
    openGaps: number;
    lessons: number;
};
export declare function sleep(mind: MindBotV2, options?: {
    maxRehearsals?: number;
    signal?: AbortSignal;
    mayContinue?: () => boolean;
    /** Checks learned claims with the mentor desk and promotes the accepted ones (curriculum.ts). It runs inside the
     *  checkpoint, so a failure takes its promotions back too. */
    claims?: () => Promise<{
        accepted: number;
        rejected: number;
        pending: number;
    }>;
}): Promise<SleepReport>;
export {};
