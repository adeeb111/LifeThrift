import type { Doc } from './find';
/** One picture in a collection's saved list (SceneBrick library/mod.rs Item). */
export interface Scene {
    file: string;
    label?: string;
    num?: number;
    created?: number;
    sha256?: string;
    caption?: string;
    text?: string | null;
    edited?: boolean;
    protected?: boolean;
    made?: boolean;
    missing?: boolean;
}
export interface Collection {
    name: string;
    evidence?: boolean;
    items: Scene[];
}
/** One spelling for a path: slashes forward, no doubled slashes, no "." segments, ".." resolved, and case folded
 *  (Windows and macOS file names ignore case; folding refuses more, never less). Symbolic links can't be seen from
 *  here: the host's own refusal on the real files covers those. */
export declare function pathKey(path: string): string;
/** Whether a path names an Evidence original, however it is spelled; a relative path matches an original it ends. */
export declare const isEvidence: (path: string) => boolean;
/** A collection's saved list as documents to index: the text already read, never read again. */
export declare function sceneDocs(folder: string, c: Collection): Doc[];
/** Reads a collection's saved list (the JSON text of .scenebrick.json); null when it isn't one. */
export declare function readCollection(name: string, json: string): Collection | null;
/** The picture a phrase names in a collection: "ss12", "#12", "number 12", "step 3", "the last one", "the first one",
 *  "the second one", or its label. */
export declare function sceneNamed(text: string, items: Scene[]): Scene | null;
/** The collection a phrase names ("Case 1042", "the case 1042 collection"), by its name. */
export declare function collectionNamed(text: string, names: string[]): string | null;
/** An action that would change an Evidence original: the refusal to say instead, or null when none is touched. */
export declare function evidenceOnly(paths: string[]): string | null;
/** What a screen's words usually mean, or null. */
export declare function screenWords(text: string): string | null;
/** What the SHA-256 chain and black-out versions are, or null. */
export declare function evidenceWords(text: string): string | null;
/** A tutorial step's words from what was clicked: its role and its label. */
export declare function stepWords(label: string, role?: string): string;
/** "Click VPN" said as a step people follow: with the role of what was clicked when it is known. */
export declare function rewordStep(step: string, role?: string): string;
/** "What does ss12 say?", "what's in the last one?", "show step 3": the picture named among the screenshots indexed
 *  (sceneDocs), with its text. Null when the question names none, or no screenshots are indexed. */
export declare function askScene(text: string, docs: Doc[]): {
    text: string;
    doc: Doc;
} | null;
