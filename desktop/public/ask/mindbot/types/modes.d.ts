export type Mode = 'dormant' | 'normal' | 'learning' | 'deep-study';
/** Each mode's budget for MindBot's own added memory, in megabytes. */
export declare const BUDGET_MB: Readonly<Record<Mode, number>>;
/** The current mode, its budget, and since when (milliseconds since the epoch). */
export interface ModeInfo {
    mode: Mode;
    budgetMb: number;
    since: number;
}
/** A module that loads something only one mode needs registers how to let it go when that mode ends (in any MindBot). */
export declare const onLeave: (mode: Mode, release: () => void) => void;
/** Asks the host's garbage collector, when the host exposed one, for a collection that gives memory back. */
export declare function reclaim(): void;
/** How much the heap may grow over a conversation before a turn's end asks for a collection that gives memory back. */
export declare const TIDY_MB = 4;
/** After a turn: once the heap has grown by more than TIDY_MB since the last collection that gave memory back, asks
 *  for one (only where the host exposed the collector, in Node), after the reply has gone and unless another turn is
 *  waiting. A conversation that moves from subject to subject leaves what each answer built as garbage, and the
 *  engine keeps the memory it grew into until a collection like this gives it back: across many subjects, +35 MB
 *  without it, +24 MB with it (docs/PERFORMANCE.md). */
export declare function tidy(waiting: () => boolean): void;
/** A turn starts: runs the collection still owed from the turn before (messages sent back to back). */
export declare function settleOwed(): void;
/** Whether every MindBot is dormant (what modules share may then be let go). */
export declare const allDormant: () => boolean;
/** One MindBot's mode. */
export declare class ModeState {
    mode: Mode;
    since: number;
    /** the ceilings the governor holds this MindBot to, by mode (megabytes) */
    budgets: Record<Mode, number>;
    constructor(budgets?: Partial<Record<Mode, number>>);
    info(): ModeInfo;
    set(next: Mode): void;
    /** A turn starts: normal. (A learning pass outside the turn line steps back on its own; normal is the stricter.) */
    beginTurn(): void;
    /** This MindBot's quiet spell ended: dormant, and when every MindBot is, what modules share is let go. */
    quiet(): void;
    /** Starts learning (or deep study) and returns how to end it, or null when it may not start now. */
    beginLearning(deep: boolean, turns: number, busy: boolean): (() => void) | null;
    /** Tests: back to dormant, without releasing anything. */
    reset(): void;
    /** A MindBot let go for good (no longer counted). */
    close(): void;
    /** Counted again (MindBot.turnOn after turnOff) */
    open(): void;
}
/** Where the shared state is now (read-only). */
export declare const modeInfo: () => ModeInfo;
/** A turn starts (shared state). */
export declare function beginTurn(): void;
/** Whether learning may start now: no turn running or waiting, and the host not busy. */
export declare const mayLearn: (turns: number, busy: boolean) => boolean;
/** Starts learning on the shared state (see ModeState.beginLearning). */
export declare function beginLearning(deep: boolean, turns: number, busy: boolean): (() => void) | null;
/** Tests: back to dormant, without releasing anything. */
export declare function resetMode(): void;
/** What a governor sees and can let go: sizes in bytes, and how to shed each (cheapest to build again first). */
export interface Sheddable {
    name: string;
    bytes(): number;
    shed(): void | Promise<void>;
}
/** One MindBot's memory now, against its mode's ceiling. */
export interface MemoryInfo {
    mode: Mode;
    estimateMB: number;
    ceilingMB: number; /** what was shed the last time it went over */
    shed: string[]; /** how many times it has shed */
    sheds: number; /** in Node: heap grown since this MindBot was made (MB), the host's share included: the heap is shared */
    heapMB?: number; /** whether heapMB is part of estimateMB (only with memory: { heap: true }) */
    heapCounted?: boolean;
}
/** Keeps one MindBot under its mode's ceiling: an estimate of its own memory (the sizes of what it holds that it
 *  knows how to size, and in Node the heap grown since it was made, the larger of the two) and, past the ceiling,
 *  sheds in order until it is under (or nothing is left to shed). A heavier mode is refused while over. */
export declare class Governor {
    private parts;
    private base;
    private modes;
    private o;
    last: string[];
    sheds: number;
    constructor(modes: ModeState, o?: {
        heap?: boolean;
    });
    add(p: Sheddable): void;
    /** The ceiling for a mode (or the current one), in bytes. */
    ceiling(mode?: Mode): number;
    private heap;
    estimate(): number;
    /** Whether a mode may start: its ceiling holds what is used already. */
    allows(mode: Mode): boolean;
    /** Sheds while over the current mode's ceiling (a dormant MindBot is held to its normal ceiling: it has just
     *  answered or is about to). Returns what was shed. */
    check(): Promise<string[]>;
    info(): MemoryInfo;
}
