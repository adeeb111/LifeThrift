export type Report = {
    id: string;
    source: string;
    negative: boolean;
    origin?: string;
    authority?: string;
    observedAt?: number;
    confidence?: number;
};
export type AssessOptions = {
    now?: number;
    /** Evidence loses half its weight every this many days (default one year). */
    halfLifeDays?: number;
    /** Probability needed to answer yes or no (default 0.85, so one ordinary source is not enough); between the two
     *  thresholds the answer is uncertain. */
    threshold?: number;
    prior?: number;
    /** Authorities from most to least trusted, for settling conflicts. */
    authorityOrder?: readonly string[];
};
export type Assessment = {
    state: "positive" | "negative" | "conflicting" | "uncertain" | "unknown";
    probability: number;
    independent: number;
    ignoredRepeats: number;
    reasons: string[];
    support: string[];
    opposition: string[];
};
export declare function assess(reports: readonly Report[], options?: AssessOptions): Assessment;
