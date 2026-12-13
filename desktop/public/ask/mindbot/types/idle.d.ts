/** A module that builds something big registers how to let it go. */
export declare const onIdle: (release: () => void) => void;
/** Lets everything registered go now (idle timer; tests; memory pressure). Never throws. */
export declare function release(): void;
/** A turn, or something a turn uses: the quiet spell starts again from now. */
export declare function touch(): void;
/** How long a quiet spell is, in milliseconds (0: never let go). */
export declare function setQuiet(ms: number): void;
export declare const quietMs: () => number;
/** One MindBot's own quiet spell (createMindBot): after `ms` with no turn of that MindBot, `then` runs (0: never).
 *  One unref'd timer at most; it never keeps a process alive. */
export declare class Quiet {
    private timer;
    ms: number;
    private then;
    constructor(ms: number, then: () => void);
    touch(): void;
    stop(): void;
}
