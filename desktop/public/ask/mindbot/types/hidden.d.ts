export declare const aimedAtAI: (text: string) => boolean;
export type Hidden = 'invisible' | 'white';
export declare const hiddenPages: (bytes: Uint8Array, pages: number[]) => Promise<Map<number, Hidden>>;
