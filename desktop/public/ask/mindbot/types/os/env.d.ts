import type { Host } from '../host';
export interface Machine {
    os?: string;
    version?: string;
    arch?: string;
    cpus?: number;
    cpuModel?: string;
    /** bytes */
    memTotal?: number;
    memFree?: number;
    /** this app's own memory, bytes */
    selfMem?: number;
    /** seconds since the machine started */
    uptime?: number;
    battery?: {
        level: number;
        charging: boolean;
    };
    processes?: {
        name: string;
        pid: number;
        mem?: number;
        cpu?: number;
    }[];
    disks?: {
        path: string;
        total: number;
        free: number;
    }[];
    /** where the figures came from */
    from: 'host' | 'browser' | 'node';
    /** browser figures are rough: deviceMemory is rounded to a power of two (up or down) and capped at 8 GB */
    rough?: boolean;
}
/** The machine now (kept for 30 seconds: asking the OS is not free). */
export declare function machine(host?: Host): Promise<Machine | null>;
/** The last machine seen for this host (or for no host), without asking again (null when never asked): never another
 *  host's (review 1, H7-42). */
export declare const lastMachine: (host?: Host) => Machine | null;
export declare const forgetMachine: () => void;
export { pressure } from './pressure';
/** The operating system MindBot itself runs on, as Node or the browser says (null when neither can tell): for when the
 *  host's figures leave it out. */
export declare function runtimeOs(): string | null;
/** "What is using my memory?" when the other programs can't be seen: where to look on the OS it runs on (the host's
 *  word for it, else the runtime's), and no advice for an OS it can't name. */
export declare function cantSeePrograms(m: Pick<Machine, 'os' | 'from'>): string;
/** A question about this machine, answered from what can be seen; null when it isn't one. */
export declare function askMachine(text: string, host?: Host): Promise<{
    text: string;
    note: string;
} | null>;
