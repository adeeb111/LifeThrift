export type Keep = 'turn' | 'session' | 'bounded' | 'days' | 'review' | 'gaps' | 'permanent' | 'source' | 'never';
export interface Policy {
    kind: string;
    what: string;
    keep: Keep;
    days?: number;
    max?: number;
    keys?: string[];
    /** loads the module that keeps it, so its expiry is registered (only when its keys, or the keys in `on`, are on disk) */
    load?: () => Promise<unknown>;
    on?: string[];
}
export declare const RETENTION: readonly Policy[];
export declare const policyOf: (kind: string) => Policy | undefined;
/** A store's entry limit from the table (fallback when it is not declared). */
export declare const limit: (kind: string, fallback: number) => number;
/** How many days a store keeps a record, or Infinity for what is kept until corrected or forgotten. */
export declare const days: (kind: string) => number;
/** Whether records of a kind may be dropped for age or a cap (false: only a correction or a forget removes them). */
export declare const mayExpire: (kind: string) => boolean;
/** A store registers how to drop what expired; returns how many records went. */
export declare function onExpire(kind: string, sweep: (now: number) => number): void;
export interface Hygiene {
    ran: boolean;
    dropped: Record<string, number>;
}
/** Drops what expired, in every store whose keys are on disk (loading its module only then). At most once an hour
 *  per namespace unless `force`. Never throws. */
export declare function maintain(o?: {
    now?: number;
    space?: string;
    force?: boolean;
}): Promise<Hygiene>;
/** Every key the namespace keeps on disk, by the kind that declared it: bytes (two a character, as stored) and keys.
 *  `undeclared`: keys no policy names (a store that skipped this table). */
export declare function census(keys?: string[], get?: (k: string) => string | null): Record<string, {
    bytes: number;
    keys: number;
}>;
