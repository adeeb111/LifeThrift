import type { Doc } from './find';
interface FileLine {
    name: string;
    path: string;
    where: string;
    text: string;
}
/** Sums and comparisons of amounts named in your files: "the rent plus the deposit", "which is more, the rent or
 *  the deposit?", "is the deposit bigger than the rent?". Each amount is the file's own, with where it is. */
export declare function fileMath(text: string, docs?: Doc[]): {
    text: string;
    cites: FileLine[];
} | null;
/** "did I pay Acme?", "is the Acme invoice paid?": yes only when a file says it was paid; a bill is not a payment. */
export declare function paidOf(text: string, lines: FileLine[]): {
    text: string;
    cites: FileLine[];
} | null;
export {};
