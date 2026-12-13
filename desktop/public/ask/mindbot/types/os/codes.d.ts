/** Win32 errors (decimal) and Winsock errors */
export declare const WIN32: Record<number, [string, string, string?]>;
/** HRESULTs and NTSTATUS codes, by their hex value (upper case, no 0x) */
export declare const HEX: Record<string, [string, string, string?]>;
/** Windows stop codes (blue screens) */
export declare const BUGCHECK: Record<string, [string, string]>;
/** Windows event IDs: [log/source, what it means] */
export declare const EVENTS: Record<number, [string, string]>;
/** Linux signals: number, name, what it does by default */
export declare const SIGNALS: [number, string, string][];
/** errno (Linux numbering) */
export declare const ERRNO: [number, string, string][];
/** shell exit codes */
export declare const EXIT: Record<number, string>;
/** well-known ports: [protocol, what] */
export declare const PORTS: Record<number, [string, string]>;
