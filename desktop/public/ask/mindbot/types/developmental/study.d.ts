import { type Meaning } from "./mir.js";
import type { Fact, MindBotV2 } from "./v2.js";
export type Document = {
    authority?: string;
    extractionConfidence?: number;
    curriculumItem?: string;
    origin?: string;
    scope?: string;
    source: string;
    revision: string;
    text: string;
};
export type Extraction = Pick<Fact, "id" | "atom" | "negative" | "span"> | {
    id: string;
    meaning: Meaning;
};
type Digest = (text: string) => string | Promise<string>;
export declare function studyDocument(engine: MindBotV2, document: Document, hash: Digest, extract: (text: string) => readonly Extraction[] | Promise<readonly Extraction[]>, canCommit?: () => boolean, skipEmpty?: boolean): Promise<number>;
export declare function studyTaxonomy(engine: MindBotV2, document: Document, curriculum: string, hash: Digest, canCommit?: () => boolean, skipEmpty?: boolean): Promise<{
    reported: number;
    unresolved: number;
}>;
export {};
