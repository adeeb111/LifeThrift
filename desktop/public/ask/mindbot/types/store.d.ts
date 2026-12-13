import type { Item, Gap } from './contracts';
export interface FileDoc {
    path: string;
    name: string;
    modified?: number;
    units: {
        where: string;
        page?: number;
        text: string;
    }[];
}
export interface FileItem extends Item {
    evidence: string;
    file: string;
    engine?: 'v1';
    src?: string;
}
/** Who or what a name is: a person (by a title) or an organisation, and the key that finds it again. */
export declare function entityOf(name: string): {
    key: string;
    family: string;
    kind: 'person' | 'org' | 'thing';
};
/** The same one ("Rogers" and "Rogers Inc."), or related ("Rogers Internet" and "Rogers Communications"), or neither. */
export declare function sameEntity(a: string, b: string): 'same' | 'related' | 'different';
/** Lines that looked like facts but were not taken, and why (the latest 200). */
export declare const rejected: () => {
    file: string;
    where: string;
    text: string;
    why: string;
}[];
/** Brings the store in step with the files given: new and changed files read, gone files forgotten. */
export declare function sync(docs: FileDoc[]): FileItem[];
export declare const fileItems: () => FileItem[];
/** The files whose facts are held now. */
export declare const filePaths: () => string[];
export declare function forgetFiles(): void;
/** Forgets one file's facts (and what was rejected from it); whether it had any. */
export declare function forgetFile(path: string): boolean;
/** The facts whose label holds the words asked about ("rent" finds "monthly rent"), best first. */
export declare function factsFor(label: string, about?: string): FileItem[];
/** Two or more files giving different values for the same thing: kept as a conflict, both sides. */
export declare function conflictsFor(label: string, about?: string): Gap | null;
