export type Cond = {
    fact: string;
    holds: boolean;
};
export type Step = {
    id: string;
    tool: string;
    /** "none": runs as planned. "confirm": the host must approve this run of it. "forbidden": never runs. */
    authorization: "none" | "confirm" | "forbidden";
    pre: Cond[];
    effects: Cond[];
    /** After the step, the first branch whose conditions hold picks the next step ("end" finishes the run); none
        means go on in order. */
    branches?: {
        when: Cond[];
        next: string;
    }[];
};
export type Procedure = {
    id: string;
    version: 1;
    steps: Step[];
};
export type Hooks = {
    /** Asked before a "confirm" step. A missing hook means no. */
    authorize?: (step: Step) => Promise<boolean>;
    /** The host's tool. MindBot passes only the tool name and the step id. */
    run: (tool: string, step: string, signal?: AbortSignal) => Promise<void>;
    /** What is true now, read from the world after a step. */
    observe: () => Promise<Set<string>>;
};
export type RunLog = {
    step: string;
    outcome: "done" | "declined" | "forbidden" | "precondition" | "unexpected" | "aborted" | "failed";
    detail?: string;
};
export declare function validateProcedure(p: unknown): asserts p is Procedure;
/** Shortest list of steps that reaches the goal from the start, using each step's preconditions and effects.
    Forbidden steps are never planned. Returns null when there is no route within the budget. */
export declare function plan(proc: Procedure, start: Set<string>, goal: Cond[], maxDepth?: number, budget?: number): string[] | null;
/** Runs a procedure from its first step, following branches, until it ends, a step fails its check, or it is stopped.
 *  The procedure is copied and frozen when the run starts, so a hook can't change a step (forbidden to none) during
 *  it. Preconditions are read again after a confirmation, since the world can change while the host asks. A hook
 *  that throws ends the run with a "failed" log entry. */
export declare function execute(input: Procedure, hooks: Hooks, options?: {
    from?: string;
    maxSteps?: number;
    signal?: AbortSignal;
}): Promise<{
    log: RunLog[];
    finished: boolean;
}>;
