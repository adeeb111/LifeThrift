import type { Doc } from '../find';
import { type Facts } from '../ontology';
/** A question with something to do after it ("what is the total for Acme invoices, make them smaller"): the question
 *  and the doing part, or null. */
export declare function mixedAsk(text: string): {
    q: string;
    act: string;
} | null;
/** A short message that only makes sense with the question before it, made whole: "and the deposit?" after "what is
 *  the monthly rent?" is "what is the deposit?"; "what about last year?" after "how much did we pay Acme this year?"
 *  swaps the time. Null when the message stands on its own. */
export declare const corrects: (bare: string) => string;
/** "no, I meant Ghana": the question before about that instead, when it is a correction and no other reading took it. */
export declare function correctedTo(prev: string, text: string): string | null;
/** "how big is it?" after a question that named two things ("how far is Lyon from Turin?"): which one, asked, rather
 *  than taking the last. Null when "it" is not asked about or the question before named one thing or none. */
export declare function itWhich(prev: string, text: string): string | null;
export declare function followUp(prev: string, text: string): string | null;
export declare const factsFor: (rows: {
    d: Doc;
    f: Facts;
}[], d: Doc) => Facts;
/** "Invoice · Acme Supplies Ltd · $3,100.00 · 4 Mar 2026" */
export declare function factLine(f: Facts, /** the file, to add its bill's stage when the connections show one ("Paid · receipt-12.pdf") */ path?: string): string;
/** The clock asked for, as the whole message: 0 for now, 1 for tomorrow, -1 for yesterday; null when it is not. */
export declare function clockAsked(text: string): number | null;
/** A question about Ask itself: how it works, whether it is online or an AI ("how does Ask <the app's name> work"). */
export declare const aboutMe: (q: string) => boolean;
export declare const SUMS: RegExp;
export declare const techLike: (raw: string) => boolean;
export declare const isBookName: (n: string) => boolean;
export declare const saysLinux: (q: string) => boolean;
