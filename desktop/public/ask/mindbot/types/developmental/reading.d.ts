import type { Atom } from "./mir.js";
export type Reading = {
    atom: Atom;
    negative: boolean;
    line: number;
    sentence: number;
};
export declare function readCurriculum(text: string, curriculum: string): {
    readings: Reading[];
    unresolved: number;
    cut: boolean;
};
