import { type Cite } from '../chat';
import type { Stage } from '../runtime';
/** The kind of question MindBot's own knowledge answered last, so "and Japan?" after "what is the capital of
 *  France?" is the same question about Japan (this conversation only). */
export declare const ASKED = "chat.asked";
/** A source naming an education package. */
export declare const pack: (title: string, id?: string) => Cite;
export declare const stage: Stage;
