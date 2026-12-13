import type { Stage } from '../runtime';
import { type HowTo } from '../host.js';
/** The goal asked for in "how do I …?", "how to …", "what are the steps to …?", "walk me through …"; null otherwise. */
export declare function goalOf(text: string): string | null;
/** The procedure whose title best fits the goal: most of its words asked for, and more than any other. */
export declare function pick(goal: string, list: HowTo[]): HowTo | null;
/** "X then Y", "first X, then Y", "X and then Y", "X, after that Y": the parts in the order asked; one part when it
 *  isn't a sequence. */
export declare function partsOf(goal: string): string[];
export declare const stage: Stage;
