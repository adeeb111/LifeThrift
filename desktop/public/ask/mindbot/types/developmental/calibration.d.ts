import type { Atom } from "./mir.js";
type Case = {
    id: string;
    query: Atom;
    expected: "positive" | "negative";
};
export declare function assessCalibration(cases: Case[], estimate: (query: Atom) => {
    state: string;
    confidence: number | null;
}): {
    total: number;
    abstained: number;
    coverage: number;
    brier: number | null;
    reliability: {
        lower: number;
        count: number;
        accuracy: number;
        meanConfidence: number;
    }[];
};
export {};
