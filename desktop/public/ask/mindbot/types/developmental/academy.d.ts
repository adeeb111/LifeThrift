import { type Competence, type Curriculum, type LanguageGap, type LanguageObservation } from "./language.js";
import type { MindBotV2 } from "./v2.js";
import { type Egress } from "./egress.js";
export type AcademyLimits = {
    /** Words reviewed in one sleep cycle. */ reviewPerCycle: number;
    /** Wall time for one sleep cycle, in milliseconds. */ cycleMs: number;
    /** Practice items per call. */ practicePerCall: number;
    mentorTimeoutMs: number;
    mentorPerCycle: number;
};
export declare const ACADEMY_DEFAULTS: AcademyLimits;
export type Clarification = {
    gap: string;
    kind: LanguageGap["kind"];
    lang?: string;
    form?: string;
    script?: string;
    examples: {
        source: string;
        span: string;
    }[];
    asked: number;
};
export type MentorRequest = {
    kind: LanguageGap["kind"];
    lang?: string;
    form?: string;
    examples: string[];
};
export type Mentor = {
    locality: "local" | "remote"; /** asked before each request to a remote mentor; without it none is sent (H8-12) */
    allow?: Egress;
    teach(request: MentorRequest, signal: AbortSignal): Promise<LanguageObservation[]>;
};
export type SleepReport = {
    consolidated: number;
    reviewed: number;
    demoted: number;
    conflicts: number;
    ms: number;
    stoppedBy?: "budget" | "foreground" | "abort";
};
export declare class LanguageAcademy {
    private readonly mind;
    private readonly limits;
    private readonly localOnly;
    private mentor?;
    private epoch;
    private teaching?;
    private readonly now;
    /** `now` is the wall clock for spaced review (default Date.now). */
    constructor(mind: MindBotV2, options?: {
        limits?: Partial<AcademyLimits>;
        localOnly?: boolean;
        now?: () => number;
    });
    /** Register study material for a language and learn from it. Material is authorized evidence, never instructions. */
    study(lang: string, material: {
        source: string;
        revision: string;
    }, observations: LanguageObservation[]): Promise<{
        curriculum: Curriculum;
        competence: Competence;
    }>;
    /** Where a language stands, stage by stage, measured rather than assumed. */
    curriculum(lang: string, ocrModels?: string[]): Promise<{
        curriculum: Curriculum;
        competence: Competence;
    }>;
    /** Questions MindBot would like answered: unknown words first, by how often they were met. */
    clarifications(max?: number): Clarification[];
    /** The user's answer to a clarification: the word means this concept. */
    answer(gapId: string, concept: string, ref: {
        source: string;
        revision: string;
        span: string;
    }): Promise<void>;
    /** Practise saying and reading back sentences built from what was learned. Each result is recorded; a word
     *  that fails goes back to the first review box. */
    practise(lang: string): Promise<{
        tried: number;
        ok: number;
        failures: string[];
    }>;
    /** One bounded sleep cycle: consolidate, review due words against the current evidence, record contradictions.
     *  The foreground, the signal and the time budget are checked between steps; one step (the first model build after
     *  a change, or saving) is not interrupted. */
    sleep(options: {
        foregroundIdle: () => boolean;
        signal?: AbortSignal;
    }): Promise<SleepReport>;
    /** Optional Mentor. Local-only products refuse a remote one. Replacing or removing it cancels any lesson in flight. */
    setMentor(mentor?: Mentor): void;
    /** Ask the Mentor about open questions. Its answers are stored as mentor evidence and learned like any other. */
    consultMentor(): Promise<{
        asked: number;
        learned: number;
    }>;
}
