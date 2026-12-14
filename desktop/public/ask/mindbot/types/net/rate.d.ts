declare const fmt: (n: number, d?: number) => string;
/** "100 Mbps", "1.5 Gbit/s", "25 MB/s", "56k": bits a second, or null. */
export declare function rateOf(s: string): number | null;
/** "10 GB", "700 MiB", "1.2 TB", "64 bytes", "100 Mbit": bits, or null. */
export declare function sizeOf(s: string): number | null;
export declare function rateText(bps: number): string;
export declare function bytesText(bits: number): string;
export declare function timeText(sec: number): string;
/** "2 hours", "30 min", "a day", "a month": seconds, or null. A month is taken as 30 days and a year as 365 (a real one
 *  may be longer); "m" alone is a minute, never a month. */
export declare function durationOf(s: string): number | null;
/** How long a transfer takes, with the payload a link really carries (about 94% of line rate over TCP/IPv4 on
 *  Ethernet with a 1500 MTU: 1448 bytes of data in every 1538 on the wire). */
export declare function transfer(bits: number, bps: number): string;
/** How much a steady rate moves in a given time. */
export declare const volume: (bps: number, sec: number) => string;
export declare const ETH_GAP = 20;
/** Frames a second a link carries at full rate for frames of this size (14 header + payload + 4 FCS, at least 64). */
export declare function wirePps(bps: number, frame: number): {
    pps: number;
    frame: number;
};
export declare const HEADERS: Record<string, [number, string]>;
/** What is left for data in an MTU after the headers named ("1500 with tcp ipv4 pppoe"). */
export declare function payload(mtu: number, names: string[]): {
    left: number;
    used: [string, number][];
};
/** How an IPv4 packet of this total size is cut to fit an MTU: each fragment's data a multiple of 8, offsets in
 *  8-byte units. */
export declare function fragments(total: number, mtu: number, ihl?: number): {
    size: number;
    data: number;
    offset: number;
    more: boolean;
}[] | null;
export declare const dbmToMw: (dbm: number) => number;
export declare const mwToDbm: (mw: number) => number;
/** Free-space path loss in dB for a distance in km and a frequency in MHz (Friis). */
export declare const fspl: (km: number, mhz: number) => number;
/** Thermal noise in dBm over a bandwidth in Hz, at 290 K, plus a receiver's noise figure. */
export declare const noise: (hz: number, nf?: number) => number;
/** A parabolic dish's gain in dBi: diameter in metres, frequency in GHz, 55% efficient unless said. */
export declare const dishGain: (m: number, ghz: number, eff?: number) => number;
export declare const FIBRE_DB_KM: Record<string, number>;
/** Fibre link loss: the glass, then 0.5 dB a connector pair and 0.1 dB a splice (TIA-568 planning values). */
export declare function fibreLoss(km: number, nm: string, connectors?: number, splices?: number): {
    total: number;
    glass: number;
    per: number;
} | null;
/** Bits a second of serialisation delay for a frame: how long one packet takes to put on the wire. */
export declare const serialisation: (bytes: number, bps: number) => number;
/** Bandwidth-delay product: what must be in flight to fill a link (the TCP window it needs). */
export declare const bdp: (bps: number, rttSec: number) => number;
export { fmt };
