export declare const KINDS: readonly ['ask', 'facts', 'folder'];
export type DbKind = typeof KINDS[number];
export declare const dbName: (space: string, kind: DbKind) => string;
