import type { Atom } from "./mir.js";
type Case = {
    id: string;
    query: Atom;
    expected: "positive" | "negative";
};
/** How well confidences match outcomes. `brier` scores only the answered cases; `brierAll` also scores every
 *  abstention as 0.5 (no information), so abstaining on every hard case cannot look well calibrated. The same query
 *  under two ids counts once. `ece` is the expected calibration error; a bin with fewer than 5 cases is `sparse`. */
export declare function assessCalibration(cases: Case[], estimate: (query: Atom) => {
    state: string;
    confidence: number | null;
}): {
    total: number;
    duplicates: number;
    abstained: number;
    noConfidence: number;
    coverage: number;
    brier: number | null;
    brierAll: number;
    ece: number | null;
    reliability: {
        lower: number;
        count: number;
        accuracy: number;
        meanConfidence: number;
        sparse: boolean;
    }[];
};
export {};
