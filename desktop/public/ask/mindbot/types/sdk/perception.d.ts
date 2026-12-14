import { type Script } from "../developmental/script.js";
import { type LanguageObservation } from "../developmental/language.js";
export type Box = {
    x: number;
    y: number;
    w: number;
    h: number;
};
export type OcrWord = {
    text: string;
    box: Box;
    confidence: number;
};
/** What an adapter is given to recognise. Rendering stays with the host; perception never touches pixels. */
export type OcrImage = {
    width: number;
    height: number;
    render(scale: number, signal: AbortSignal): Promise<unknown>;
};
export interface OcrAdapter {
    readonly id: string;
    /** remote adapters send pixels off the device and are refused wherever the product is local-only. */
    readonly locality: "local" | "remote";
    /** Installed recognition models, by the engine's own codes (for Tesseract: eng, ben, chi_sim, ...). */
    languages(): Promise<string[]>;
    recognize(input: {
        image: OcrImage;
        scale: number;
        languages: string[];
        signal: AbortSignal;
    }): Promise<{
        words: OcrWord[];
    }>;
}
export type PageInput = {
    page: number;
    width: number;
    height: number;
    /** The text layer the host extracted (PDF text, DOCX runs). Optional boxes are in page units. */
    textLayer?: {
        text: string;
        lines?: {
            text: string;
            box: Box;
        }[];
    };
    image?: OcrImage;
    /** Where the page has pictures, in page units. A page with a good text layer is still read by OCR inside these,
     *  so text in a picture (a scanned stamp, a chart label) is not lost. */
    images?: Box[];
};
export type SourceKind = "pdf" | "image" | "screenshot" | "mixed" | "document" | "conversation" | "record" | "app-data";
export type SourceInput = {
    source: string;
    revision: string;
    kind: SourceKind;
    pages: PageInput[];
    /** Languages the host or user says the source is in, by the OCR engine's codes or language codes. */
    hint?: {
        ocr?: string[];
        lang?: string;
    };
};
/** What the user authorized: which product reads, and exactly which sources. */
export type Grant = {
    product: string;
    sources: string[];
    purpose: string;
};
export type Budget = {
    maxPages: number;
    maxPixels: number;
    deadlineMs: number;
    maxOcrPasses?: number;
    signal?: AbortSignal;
};
export type Unit = {
    source: string;
    revision: string;
    page: number;
    line: number;
    text: string;
    box?: Box;
    confidence?: number;
    origin: "text-layer" | "ocr" | "provided";
    extractor: string;
    ocrLanguages?: string[];
    scripts: Script[];
    trust: "untrusted-data";
    /** hidden characters (zero-width, direction marks, tags) taken out of this line's text, when there were any */
    hidden?: number;
};
export type IngestResult = {
    units: Unit[];
    /** Next page to read; undefined when the source is finished. Pass it back to continue. */
    cursor?: number;
    skipped: {
        page: number;
        reason: "budget" | "no-image" | "no-ocr" | "aborted" | "deadline" | "empty" | "ocr-busy" | "images-budget" | "ocr-error";
    }[];
    usage: {
        pages: number;
        pixels: number;
        ms: number;
        ocrPasses: number;
    };
};
/** OCR models that serve each script. Only models the adapter reports as installed are ever used. */
export declare const OCR_BY_SCRIPT: Readonly<Partial<Record<Script, string[]>>>;
/** A text layer is used instead of OCR when it has enough real letters and few broken characters. */
export declare function reliableTextLayer(text: string | undefined): boolean;
/** With line boxes, a text layer stands in for OCR only when its lines reach down the page: a header or footer line, or
 *  a small layer over a scanned body, does not (H8-108). Without boxes it cannot be told, and the letters decide. */
export declare function coversPage(page: Pick<PageInput, "height" | "textLayer">): boolean;
export declare class Perception {
    private stuck?;
    /** True while an OCR adapter that ignored a stop is still working. */
    get ocrBusy(): boolean;
    private readonly product;
    private readonly localOnly;
    private readonly ocr?;
    private installed?;
    private readonly recent;
    /** what grants may be for; a grant for another purpose is refused (H8-109) */
    private readonly purposes?;
    constructor(options: {
        product: string;
        localOnly?: boolean;
        ocr?: OcrAdapter;
        purposes?: string[];
    });
    /** Installed OCR models, discovered from the adapter once. An adapter that does not answer within waitMs counts
     *  as having none for now, and is asked again next time. */
    ocrLanguages(waitMs?: number): Promise<string[]>;
    /** Read part of a source under a grant and a budget. Call again with the returned cursor to continue. */
    ingest(input: SourceInput, grant: Grant, budget: Budget, cursor?: number): Promise<IngestResult>;
    private pushText;
    /** Choose OCR models: the host's hint, then the scripts in any partial text layer, then what earlier pages of
     *  this source used, then a probe with one installed model whose result names the script for a second pass. */
    private recognisePage;
}
/** OCR words in reading order (H8-112). Words are grouped into rows by vertical overlap; a row is split where the gap
 *  between words is wider than a column gutter; where rows run side by side in columns, each column is read top to
 *  bottom before the next. Right-to-left text reads its columns and its words from the right. */
export declare function readingOrder(words: OcrWord[]): OcrWord[][];
/** Turn perceived units into language evidence: one utterance per sentence, with its page and line as the span.
 *  OCR lines below the confidence floor are kept out; they would teach misread words. */
export declare function unitsToObservations(units: Unit[], options?: {
    lang?: string;
    minConfidence?: number;
    max?: number;
    /** what the units were read from; a document unless the caller says it was a conversation (H8-114) */
    origin?: "document" | "conversation";
    /** Filled with what was left out, so nothing is dropped silently. */
    report?: {
        lowConfidence: number;
        tooLong: number;
        overMax: number;
    };
}): LanguageObservation[];
