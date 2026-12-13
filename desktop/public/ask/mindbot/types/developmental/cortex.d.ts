import type { ResourceDecision } from "./resources.js";
export type CurriculumItem = {
    id: string;
    topics: string[];
    prerequisites: string[];
    expectedBytes: number;
};
export type CurriculumRecord = {
    item: CurriculumItem;
    attempts: number;
    studied: boolean;
};
type Result = {
    reported: number;
    unresolved: number;
};
/** Cooperative study queue. The host controls when a turn runs and supplies authorized material. */
export declare class Cortex {
    private readonly queue;
    private readonly studied;
    private readonly attempts;
    private busy;
    restore(records: CurriculumRecord[]): void;
    snapshot(): CurriculumRecord[];
    enqueue(item: CurriculumItem): void;
    /** priorities: topic scores (see resources.ts priorities()); higher goes first after the requested topic. */
    next(topic: string | null, maxBytes: number, priorities?: Record<string, number>): CurriculumItem | undefined;
    studyOne(topic: string | null, options: {
        maxBytes: number;
        foregroundIdle: () => boolean;
        signal?: AbortSignal;
        /** Device budgets; study waits when this says no. */
        resources?: () => ResourceDecision;
        onWait?: (reason: string) => void;
        priorities?: Record<string, number>;
    }, study: (item: CurriculumItem, signal?: AbortSignal) => Promise<Result>): Promise<{
        reported: number;
        unresolved: number;
        item: string;
    } | undefined>;
}
export {};
