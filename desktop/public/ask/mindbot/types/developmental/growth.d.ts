import { type Example, type Meaning } from "./lab.js";
export type Act = "acknowledge" | "clarify" | "answer" | "close";
export type Experience = {
    kind: "language";
    example: Example;
} | {
    kind: "feedback";
    context: string;
    act: Act;
    reward: -1 | 1;
} | {
    kind: "reject";
    text: string;
};
/** Where an experience came from in the research engine's memory (MIR evidence: a fact's source, revision and id). */
export type ExperienceRef = {
    source: string;
    revision: string;
    id: string;
};
type Entry = {
    id: number;
    event: Experience;
    ref?: ExperienceRef;
};
export declare class Growth {
    private journal;
    private cursor;
    private next;
    private language;
    private facts;
    private policy;
    private questions;
    private readonly enabled;
    constructor(enabled?: boolean);
    /** Journals an experience. `ref`: the MIR evidence it was read from (v2.ts experience), so every proof this view
     *  gives can be traced back to the facts it stands on (evidence()). */
    observe(event: Experience, ref?: ExperienceRef): number | undefined;
    /** The MIR evidence behind journal entries (a path's proof, an association's ids), in order; entries observed
     *  without a reference are left out. */
    evidence(ids: number[]): ExperienceRef[];
    sleep(limit?: number): number;
    interpret(text: string): Meaning | undefined;
    associations(entity: string): {
        meaning: Meaning;
        ids: number[];
    }[];
    path(subject: string, relation: string, object: string): {
        kind: "observed-relation-chain";
        proof: number[];
    } | undefined;
    choose(context: string): Act;
    curiosity(context: string): boolean;
    compose(m: Meaning): string | undefined;
    forget(id: number): boolean;
    private rebuild;
    snapshot(): {
        version: 1;
        journal: Entry[];
        cursor: number;
        next: number;
    };
    static restore(data: ReturnType<Growth["snapshot"]>): Growth;
    stats(): {
        pending: number;
        processed: number;
        relations: number;
        language: {
            observations: number;
            candidates: number;
            eligible: number;
        };
        policyContexts: number;
    };
    clear(): void;
}
export {};
