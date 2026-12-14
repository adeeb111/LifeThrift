import type { Unit } from "./perception.js";
export type Structure = {
    kind: "heading";
    level: number;
} | {
    kind: "paragraph";
} | {
    kind: "row";
    table: string;
    row: number;
} | {
    kind: "field";
    path: string;
} | {
    kind: "comment";
    language: string;
} | {
    kind: "symbol";
    language: string;
    symbol: string;
} | {
    kind: "log";
    level?: string;
    time?: string;
} | {
    kind: "slide";
    slide: number;
    part: "title" | "bullet" | "notes";
};
export type StructuredUnit = Unit & {
    structure: Structure;
    section?: string;
};
export type FormatName = "csv" | "json" | "html" | "markdown" | "code" | "log" | "text";
export type FormatInput = {
    source: string;
    revision: string;
    format: FormatName;
    text: string;
    name?: string;
};
export type Piece = {
    units: StructuredUnit[];
    cursor?: number;
    total: number;
    /** what was left out or read with a caveat (too deep, too many, keys given twice), so nothing is dropped silently */
    notes?: string[];
};
/** RFC 4180 CSV with quoted fields. The delimiter is found from the first line (comma, semicolon or tab). */
export declare function parseCsv(text: string, maxRows?: number): string[][];
/** A table the host opened (a spreadsheet sheet, a CSV). Each row becomes "header: value; header: value". */
export declare function tableUnits(input: {
    source: string;
    revision: string;
}, table: {
    name: string;
    headers: string[];
    rows: string[][];
}): StructuredUnit[];
/** Slides the host opened: titles, bullets and speaker notes. */
export declare function slideUnits(input: {
    source: string;
    revision: string;
}, slides: {
    title?: string;
    bullets?: string[];
    notes?: string;
}[]): StructuredUnit[];
/** Paths of object keys given twice in one object (JSON.parse keeps the last silently). Read in one pass. */
export declare function duplicateKeys(text: string, max?: number): string[];
/** HTML with comments, never-read elements and hidden elements taken out, image alt text put in, and each link's
 *  address said after its text. One pass; closing tags are looked for with indexOf, so unclosed input stays linear. */
export declare function cleanHtml(text: string): string;
type CommentStyle = {
    line?: string;
    block?: [string, string];
    strings: string[];
    triple?: boolean;
    wordStart?: boolean;
    symbol?: RegExp;
};
/** Comments in source code, found by reading strings and comments in order: a comment mark inside a string is not a
 *  comment, and code inside a comment is not code (H8-119). Also returns the text with strings and comments blanked
 *  (newlines kept), where names are looked for. Python's triple-quoted strings count as comments (docstrings). */
export declare function scanCode(text: string, style: CommentStyle): {
    comments: {
        at: number;
        text: string;
    }[];
    masked: string;
};
/** Reads a document and returns up to maxUnits units from the cursor on. */
export declare function readFormat(input: FormatInput, options?: {
    cursor?: number;
    maxUnits?: number;
}): Piece;
/** Picks a format from a file name. Unknown names read as plain text. */
export declare function formatOf(name: string): FormatName;
export {};
