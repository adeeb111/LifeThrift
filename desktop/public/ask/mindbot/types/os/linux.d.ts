import type { Verdict } from './windows';
/** process name: [what it is, verdict] (kernel threads are matched by their stem: kworker/0:1 is kworker) */
export declare const LINUX_PROCS: Record<string, [string, Verdict]>;
export declare const LINUX_COMMANDS: Record<string, string>;
export declare const LINUX_PATHS: [RegExp, string][];
export declare const LINUX_HOWTO: [RegExp, string][];
