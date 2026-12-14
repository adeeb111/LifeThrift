import type { Atom } from './developmental/mir';
import type { MindBotV2, Fact as V2Fact } from './developmental/v2';
/** A fact as general knowledge keeps it: only what answers read. */
type Fact = Pick<V2Fact, 'id' | 'source' | 'atom' | 'negative'>;
/** Whether the general mind has been asked for yet (it is never built at import time). */
export declare const generalBuilt: () => boolean;
/** Lets the general mind go (tests; memory pressure; idle.ts after a quiet spell). The next question builds it again. */
export declare const dropGeneral: () => void;
/** The slim index: every fact the packages give, in the order a V2 mind holds them, one line each, with the digests
 *  of the packages it was made from. Written by `npm run education:general-index`; tests/general-index.test.ts
 *  checks that it is what installing the pinned packages into a V2 mind gives, report for report. */
export interface GeneralIndex {
    format: 'mindbot-general-index';
    version: 1;
    digests: Record<string, string>;
    titles: [string, string, string, string][];
    facts: string;
    notes?: Record<string, string>;
}
/** Package facts with a note (T6-15), by the id the fact has once installed ("package.<id>.<fact id>"). */
type Noted = {
    package: {
        id: string;
        facts?: {
            id: string;
            note?: string;
        }[];
    };
};
/** The slim index made from a V2 mind with the packages installed (the generator and its test). */
export declare function indexOf(mind: MindBotV2, pkgs: (Noted & {
    package: {
        title: string;
        domain: string;
    };
})[], digests: Record<string, string>): GeneralIndex;
/** The facts the slim index holds, in the V2 mind's order (its test). */
export declare function readIndex(ix: GeneralIndex): Fact[];
/** The packages pinned in education/manifest.json that hold facts. */
export declare function pinnedRows(): Promise<{
    id: string;
    digest: string;
}[]>;
/** A name as the packages write it: "the United States" -> "united-states", "Washington DC" -> "washington-dc". */
export declare const slug: (s: string) => string;
/** A package's name for something, said in words; `cap` for names of places, months, days and planets. */
export declare function shown(id: string, cap?: boolean): string;
/** "a planet", "an odd number" */
export declare const kind: (c: string) => string;
/** A fact in words, for answers and for the steps of a reasoned answer. `given` holds names as the person typed them. */
export declare function phrase(a: Atom, negative?: boolean, cap?: boolean, given?: Record<string, string>): string;
export interface GeneralAnswer {
    text: string;
    atom: Atom;
    negative: boolean;
    package: {
        id: string;
        title: string;
    };
}
/** What `kind` of question the person asked last, to read "and Japan?" after "what is the capital of France?". */
export interface Asked {
    rel: string;
    find: 0 | 1;
}
/** An answer from the packages, or null (never throws). `asked` is the kind of question answered before, so a
 *  follow-up such as "and Japan?" or "what about Spain?" is read as the same question about something else. */
export declare function askGeneral(text: string, asked?: Asked | null): Promise<(GeneralAnswer & {
    asked?: Asked;
}) | null>;
/** The packages' facts for reasoning (reason.ts reasonGeneric): undisputed ones, and the denials (negative), with where
 *  each came from.
 *  Builds the general mind on first use; empty when it can't. */
export type Background = {
    atom: Atom;
    from: string;
    cap: boolean;
    negative?: boolean;
}[];
export declare function background(): Promise<Background>;
export {};
