import type { Host } from '../host';
export type Pressure = 'ok' | 'tight' | 'critical';
/** Critical below 5% free or 300 MB, tight below 12% or 1 GB; a battery under 15% that is not charging is tight. */
export declare function pressure(m: {
    memTotal?: number;
    memFree?: number;
    battery?: {
        level: number;
        charging: boolean;
    };
} | null): Pressure;
/** The pressure now, as cheaply as it can be known. */
export declare function pressureNow(host: Host): Promise<Pressure>;
export declare const forgetPressure: () => void;
