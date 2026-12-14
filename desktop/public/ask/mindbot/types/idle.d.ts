/** A module that builds something big registers how to let it go. The same function is registered once; the
 *  returned function takes it back (review 1, H7-55). */
export declare const onIdle: (release: () => void) => (() => void);
/** Lets everything registered go now (tests; forget; a MindBot let go). Never throws. */
export declare function release(): void;
/** The turn line starts work: until the returned end(), releases wait. */
export declare function hold(): () => void;
/** Whether work on the turn line is running now. */
export declare const holding: () => boolean;
/** Runs `f` now when nothing holds the line, else as soon as the work holding it ends. The promise settles then. */
export declare function whenFree<T>(f: () => T | Promise<T>): Promise<T>;
/** release(), when nothing holds the line. */
export declare const releaseWhenFree: () => Promise<void>;
export declare const quietGate: (f: () => boolean) => void;
/** A turn, or something a turn uses: the quiet spell starts again from now. */
export declare function touch(): void;
/** How long the page-wide quiet spell is, in milliseconds (0: never let go). For a page without createMindBot; each
 *  MindBot keeps its own spell (createMindBot idleMs) and never changes this one (review 1, H7-16). */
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
