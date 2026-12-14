/** A colour as [r, g, b] (0-255), from #rgb, #rrggbb, rgb(r, g, b) or a basic name. */
export declare function colourOf(s: string): [number, number, number] | null;
/** A colour with its opacity, 0-1: #rgb, #rgba, #rrggbb, #rrggbbaa, rgb()/rgba() with commas or the modern
 *  "rgb(0 0 0 / .1)", or a basic name. */
export declare function colourAlpha(s: string): [number, number, number, number] | null;
/** The contrast ratio of two colours, 1 to 21. */
export declare const contrast: (a: [number, number, number], b: [number, number, number]) => number;
/** Reads pasted HTML or CSS for the rules that can be checked in code; null when the text is not code. */
export declare function checkCode(code: string): string | null;
/** The answer, or null when the text isn't about design. */
export declare function designAnswer(text: string, note?: (s: string) => void): string | null;
