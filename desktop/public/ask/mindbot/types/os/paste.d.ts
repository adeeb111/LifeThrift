import { type Route } from '../net/ip';
export interface Proc {
    name: string;
    pid: number;
    mem?: number;
    cpu?: number;
    user?: string;
    state?: string;
    cmd?: string;
    ppid?: number;
}
export interface Conn {
    proto: string;
    local: string;
    remote: string;
    state: string;
    pid?: number;
    prog?: string;
}
export interface Iface {
    name: string;
    addrs: string[];
    mask?: string;
    gw?: string[];
    dns?: string[];
    mac?: string;
    dhcp?: boolean;
    up?: boolean;
    mtu?: number;
}
export interface Disk {
    fs: string;
    size: string;
    used: string;
    avail: string;
    pct: number;
    on: string;
}
/** What a paste was read as, kept for questions about it. */
export interface Read {
    kind: string;
    os: 'windows' | 'linux' | 'network' | 'any';
    title: string;
    procs?: Proc[];
    conns?: Conn[];
    routes?: {
        net: string;
        via?: string;
        dev?: string;
        metric?: number;
    }[];
    ifaces?: Iface[];
    disks?: Disk[];
    facts?: [string, string][];
    /** read only to this line: the paste was longer */
    cut?: number;
    at: number;
}
export declare const memText: (b: number) => string;
export declare function winProc(b: string, shown?: string): [string, string, string?] | null;
/** What a process is, on Windows or Linux, from its name ("svchost.exe", "kworker/0:1H-kblockd"). */
export declare function procInfo(name: string, os?: 'windows' | 'linux' | 'any', path?: string): {
    what: string;
    verdict: string;
    lookalike?: string;
} | null;
export declare const VERDICT: Record<string, string>;
/** What a service's or program's log line usually means. */
export declare function logHint(all: string): string | null;
/** A cheap test, before anything is loaded: does this look like something printed by a computer? */
export declare const PASTE_HINT: RegExp;
/** What a paste is and says, or null when it isn't output this knows. */
export declare function readPaste(text: string): Read | null;
/** processes of one name added up: "chrome x23, 2.1 GB" */
export declare function groups(ps: Proc[]): {
    name: string;
    n: number;
    mem: number;
    cpu: number;
}[];
/** Remote-control tools, with or without a per-install suffix. */
export declare const REMOTE: RegExp;
/** What was read, said in a few short paragraphs. */
export declare function describe(r: Read, names?: Map<number, string>): string;
export declare function keep(r: Read): void;
export declare function kept(): Read | null;
/** PID to name, from the last process list pasted (so a netstat paste afterwards names its PIDs). */
export declare function keptNames(): Map<number, string> | undefined;
export declare function forget(): void;
/** Routes as the route lookup needs them. */
export declare const routeList: (r: Read) => Route[];
