import { type CurriculumItem, type CurriculumRecord } from "./cortex.js";
import { type Card, type ReviewLog } from "./spaced.js";
import { type Teacher } from "./mentor.js";
import { type EducationPackage, type PackageFact } from "./package.js";
import type { Atom } from "./mir.js";
import type { MindBotV2 } from "./v2.js";
import type { Kept } from "../space.js";
export declare const PRIORITIES: {
    english: number;
};
export declare const LESSONS_PER_ITEM = 16;
export declare const FACTS_PER_ITEM = 48;
export type CurriculumPart = {
    pkg: string;
    release: string;
    domain: string;
    kind: "lessons" | "facts";
    from: number;
    to: number;
};
/** A claim read in a document or said in conversation, waiting for the mentor desk. */
export type LearnedClaim = {
    atom: Atom;
    negative: boolean;
    source: string;
    at: number;
    tries: number;
};
export type CurriculumState = {
    v: 1;
    cortex: CurriculumRecord[];
    cards: Card[];
    logs: ReviewLog[];
    pending: LearnedClaim[];
    accepted: LearnedClaim[];
    rejected: {
        claim: LearnedClaim;
        why: string;
    }[];
};
export type SliceReport = {
    ran: boolean;
    /** why nothing (or not everything) ran: busy, resources:<reason>, done, stopped */
    waited?: string;
    studied?: string;
    reviewed: number;
    sleep?: {
        steps: string[];
        stopped?: string;
        restored: boolean;
        lexemes: number;
        claims?: {
            accepted: number;
            rejected: number;
            pending: number;
        };
    };
};
export type CurriculumProgress = {
    items: number;
    studied: number;
    next: string | null;
    due: number;
    domains: Record<string, {
        level: number;
        mastered: number;
        total: number;
    }>;
    /** English words the language memory has kept (consolidated lexemes) */
    words: number;
    claims: {
        pending: number;
        accepted: number;
        rejected: number;
    };
};
/** The curriculum items for a set of packages, with what each item covers. */
export declare function buildCurriculum(packages: readonly EducationPackage[]): {
    items: CurriculumItem[];
    parts: Map<string, CurriculumPart>;
};
/** The facts of every studied facts item: what the education teacher may vouch for. */
export declare function studiedFacts(state: CurriculumState, packages: readonly EducationPackage[]): PackageFact[];
/** Reads the kept progress; anything unreadable starts again from nothing (progress, never knowledge, is lost). */
export declare function readState(kept: Pick<Kept, "getItem">): CurriculumState;
export declare function writeState(kept: Pick<Kept, "setItem">, s: CurriculumState): void;
export type SliceOptions = {
    mind: MindBotV2;
    packages: () => Promise<EducationPackage[]>;
    kept: Pick<Kept, "getItem" | "setItem">;
    /** true while nothing else wants the foreground; checked between steps */
    idle: () => boolean;
    now?: number;
    /** extra teachers the host supplies; a remote one only when `allowRemote` */
    teachers?: Teacher[];
    allowRemote?: boolean;
    /** how many teachers must agree before a claim is promoted (default 1: the education teacher) */
    agreement?: number;
    /** claims checked per slice (default 8) */
    claimsPerSlice?: number;
    reviewsPerSlice?: number;
};
/** One idle slice: study the next item, review due cards, then sleep (consolidate, check claims). Never throws. */
export declare function studySlice(o: SliceOptions): Promise<SliceReport>;
/** Forgets every claim that came from `source` (a document forgotten, forget.ts): waiting, accepted or refused. When
 *  an accepted one went and `mind` is given, the claims the engine treats as accepted are written again without it.
 *  How many claims went. */
export declare function forgetClaimsFrom(kept: Pick<Kept, "getItem" | "setItem">, source: string, mind?: MindBotV2): Promise<number>;
/** Every source a queued, accepted or rejected claim was read in. */
export declare function claimSources(kept: Pick<Kept, "getItem" | "setItem">): string[];
/** Queues a claim read in a document or said in conversation for the mentor desk. Returns false when it is malformed
 *  or already queued. */
export declare function queueClaim(kept: Pick<Kept, "getItem" | "setItem">, claim: {
    atom: Atom;
    negative?: boolean;
    source: string;
}, now?: number): boolean;
/** Where the curriculum stands. `mind` (optional) adds how many words the language memory has kept. */
export declare function progress(kept: Pick<Kept, "getItem">, packages: EducationPackage[], mind?: MindBotV2, now?: number): Promise<CurriculumProgress>;
/** The education packages MindBot comes with, checked; a package that fails to load or check is left out. */
export declare function educationPackages(): Promise<EducationPackage[]>;
