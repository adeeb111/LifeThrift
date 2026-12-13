import type { MindBotV2 } from "./v2.js";
export declare class ResearchDialogue {
    private relation;
    private subject;
    private readonly engine;
    private readonly curriculum;
    constructor(engine: MindBotV2, curriculum: string);
    reset(): void;
    answer(text: string): {
        text: string;
        evidence: {
            id: string;
            source: string;
            revision: string;
            negative: boolean;
            span?: string | undefined;
        }[];
        proof?: undefined;
    } | {
        text: string;
        evidence: {
            source: string;
            revision: string;
            id: string;
            negative: boolean;
            span: undefined;
        }[];
        proof: import("./taxonomy.js").TaxonomyProof;
    } | undefined;
}
