import { type Doc } from '../find';
import { Reply, Sources } from '../chat';
export type SearchCarry = {
    docs: Doc[];
    every: Doc[];
    late: () => boolean;
    H: typeof import('../here') | null;
    narrow: (ds: Doc[]) => Doc[];
    note: (x: string) => void;
    span: ReturnType<typeof import('../when').whenSaid>;
    toolsFor: () => Promise<Reply | null>;
    unsaid: string;
    what: ReturnType<typeof import('../find').intent>;
};
export declare function searchFiles(text: string, src: Sources, typed: string, followed: [string, string] | undefined, c: SearchCarry): Promise<Reply>;
