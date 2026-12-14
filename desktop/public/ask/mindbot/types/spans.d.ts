export interface Span {
    /** where the opening mark starts and ends */
    start: number;
    openEnd: number;
    /** where the closing mark starts and ends; both are text.length when it never closes */
    closeStart: number;
    end: number;
    closed: boolean;
    open: RegExpExecArray;
}
/** Every opening mark (open must have the g flag) with its first closing mark after it. Spans never overlap: the next
 *  opening mark is looked for after the last close. With `unclosed: 'end'` an opening mark with no close runs to the
 *  end of the text (how a browser reads an unclosed script); with 'skip' it is left out and the search goes on. */
export declare function closedSpans(text: string, open: RegExp, closeOf: (m: RegExpExecArray) => string, options?: {
    caseless?: boolean;
    unclosed?: 'end' | 'skip';
}): Span[];
/** The text with every span replaced by what `by` returns for it. */
export declare function replaceSpans(text: string, spans: Span[], by: (s: Span) => string): string;
