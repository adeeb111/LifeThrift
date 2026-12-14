export declare function idbOpen(name: string, upgrade: (d: IDBDatabase) => void, o?: {
    ms?: number;
    onClose?: () => void;
}): Promise<IDBDatabase | null>;
