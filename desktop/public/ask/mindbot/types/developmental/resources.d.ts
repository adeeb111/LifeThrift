export type ResourceSample = {
    /** 0..1 and whether the device is charging. Absent on devices without a battery or where it can't be read. */
    battery?: {
        level: number;
        charging: boolean;
    };
    freeMemoryMB?: number;
    freeDiskMB?: number;
    /** Load per core, 0..1 and above. */
    cpuLoad?: number;
    foregroundBusy?: boolean;
};
export type ResourcePolicy = {
    minBattery: number;
    minFreeMemoryMB: number;
    minFreeDiskMB: number;
    maxCpuLoad: number;
};
export type ResourceDecision = {
    ok: true;
} | {
    ok: false;
    reason: "battery" | "memory" | "disk" | "cpu" | "foreground" | "invalid";
};
/** Sized for a 4 GB dual-core laptop. */
export declare const DEFAULT_POLICY: ResourcePolicy;
/** Whether study may run now. A sample that measured nothing at all (no memory, disk, CPU or battery) says nothing
 *  about the device: study waits ("invalid") rather than running blind; a host that cannot sample passes no sampler. */
export declare function mayStudy(sample: ResourceSample, policy?: ResourcePolicy): ResourceDecision;
/** Topics ranked for study: open questions first, then what the person asked about recently, then the rest. */
export declare function priorities(input: {
    gaps: Record<string, number>;
    recent: string[];
    topics: string[];
}): Record<string, number>;
