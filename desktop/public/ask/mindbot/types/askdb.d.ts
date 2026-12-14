/** A value kept under a name, or null. */
export declare function kvGet<T>(key: string): Promise<T | null>;
/** Keeps a value under a name; `cap` is how much of localStorage it may use when IndexedDB cannot be opened. True when
 *  it was kept (false: this session only). */
export declare function kvSet(key: string, value: unknown, cap?: number): Promise<boolean>;
/** Deletes a value; true when it is gone (review 1, H1-8: a forget hears when a delete did not land, and is tried again) */
export declare function kvDel(key: string): Promise<boolean>;
/** Throws when a write or delete did not land: a forget's store then counts as not reached (forget.ts journal) */
export declare function landed(ok: boolean, what: string): void;
