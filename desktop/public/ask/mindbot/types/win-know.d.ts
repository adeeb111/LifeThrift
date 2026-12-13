/** term → [plain meaning, other names people use]. One or two sentences each. */
export declare const WIN_TERMS: Record<string, [string, string[]]>;
/** The Windows term a word or phrase names, or null. */
export declare const winTermOf: (w: string) => string | null;
/** Win32 error codes Windows shows most (winerror.h), in plain words, with the first thing to try. */
export declare const WIN32: Record<number, string>;
/** Error codes that are HRESULTs of their own (not Win32 errors wrapped in one). */
export declare const HRESULTS: Record<string, string>;
/** Blue-screen stop codes: name → [code, what it means, first thing to try]. */
export declare const STOP_CODES: Record<string, [number, string, string]>;
/** Facility 7 (FACILITY_WIN32) in an HRESULT: 0x8007XXXX carries Win32 error XXXX. */
export declare function decodeCode(raw: string, blueScreen?: boolean): string | null;
/** A drive sold as `n` units shows less in Windows: makers count 1 GB as 1,000,000,000 bytes, Windows counts GB as
 *  1,073,741,824 (2^30) but still writes "GB". Nothing is missing. */
export declare function driveShows(n: number, unit: string): string;
/** Whether Windows allows a file or folder name, and why not. */
export declare function nameProblem(name: string): string | null;
/** what → [where in Settings, its ms-settings: page]. */
export declare const SETTINGS: [RegExp, string, string][];
/** Keyboard shortcuts: what → keys. */
export declare const SHORTCUTS: [RegExp, string, string][];
/** Built-in commands: name → [what it does, needs administrator]. */
export declare const COMMANDS: Record<string, [string, boolean]>;
/** Battery wear from the two numbers powercfg /batteryreport shows. */
export declare function batteryWear(design: number, full: number): string | null;
/** "Is it my PC or the network?" - the one rule that tells them apart. */
export declare const PC_OR_NET = "Tell them apart by what is slow. If everything is slow - opening apps, the Start menu, typing - it is the PC: check CPU, memory and disk in Task Manager (Ctrl+Shift+Esc). If only online things are slow - sites, downloads, calls - and the PC is quick otherwise, it is the network: ping your router, then 8.8.8.8, to see where. If games stutter but ping is steady, it is usually the PC (CPU or GPU at 100%, or heat).";
/** id → [log and source, what it means]. Only IDs whose meaning doesn't depend on the program that wrote them. */
export declare const EVENT_IDS: Record<number, [string, string]>;
/** What a running process is, and whether it is safe to end. */
export declare function processAnswer(name: string): string | null;
/** An answer from this knowledge, or null when the text isn't asking for it. */
export declare function winAnswer(text: string, note?: (s: string) => void): string | null;
