import type { OcrAdapter } from "./perception.js";
/** Whether files under `base` come from this device: a relative path, file:, blob: or data:, or http(s) to loopback.
 *  Anything else is fetched over the network, and the adapter says so (H8-107). */
export declare function baseOnDevice(base: string): boolean;
type Worker = {
    recognize(image: unknown, options: Record<string, unknown>, output: Record<string, unknown>): Promise<{
        data: {
            blocks?: Block[];
        };
    }>;
    terminate(): Promise<unknown>;
};
type Block = {
    paragraphs?: {
        lines?: {
            words?: {
                text: string;
                confidence: number;
                bbox: {
                    x0: number;
                    y0: number;
                    x1: number;
                    y1: number;
                };
            }[];
        }[];
    }[];
};
type Tesseract = {
    createWorker(langs: string[], oem: number, options: Record<string, unknown>): Promise<Worker>;
};
export declare function tesseractAdapter(options: {
    /** The host's own import of tesseract.js, so MindBot adds no dependency. */
    engine: Tesseract;
    /** Where the host serves worker.min.js, the wasm core and *.traineddata.gz files, all on the device. */
    base: string;
    /** Model codes the host ships, for example PDFBrick's 21 (eng, chi_sim, ..., ita). */
    installed: string[];
    minConfidence?: number;
}): OcrAdapter;
export {};
