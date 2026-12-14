import { type Doc, type Answer, whatHead } from './find';
import type { Meaning } from './meaning';
/** A word the documents of this turn have, as typed ("vpls" where a file says VPLS), is theirs: never "fixed" to a
 *  common word. The plain-words changes that undo none of those, and the text with the documents' words put back
 *  (MB-T06). Only the words plain() would change are looked for. */
export declare function keepDocWords(text: string, changes: [string, string][], docs: Doc[]): {
    text: string;
    changes: [string, string][];
};
/** A thing called by the name you gave it ("is bgp up on the ottawa core" after "the ottawa core is PE1-OTT"): the
 *  question with the name in its place, which is what the files say (MB-T08); the text as it was otherwise. */
export declare function byNames(text: string, names: {
    called: string;
    name: string;
}[], note: (s: string) => void): string;
/** The question with its state word swapped for the opposite ("is bgp up on PE1" -> "is bgp down on PE1"), or null
 *  (MB-T03). */
export declare function oppositeState(q: string): string | null;
/** A yes or no about a state ("is bgp up on PE1"): the lines that say the opposite state of the same thing answer it
 *  too, and are added to the answer, never left out because they lack the word asked (MB-T03). */
export declare function withOpposite(q: string, a: Answer, docs: Doc[], k: number, m: Meaning | null | undefined, note: (s: string) => void): Promise<Answer>;
export { whatHead };
/** The words no file has that are what is asked about, so the lines with the other words are about something else
 *  (MB-T10): the action of an order ("erase the case folder", "ssh into the router"), and the last word of a question
 *  whose lines hold just one other word of it ("router" for "my router password"; "net pay this period" found by "net
 *  pay" is the answer), and with kindToo the kind a "what is the …" asks for (whatHead). Empty when none. */
export declare function absentHeads(question: string, absent: string[], kindToo?: boolean): string[];
