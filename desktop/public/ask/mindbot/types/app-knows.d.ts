import { type Knows, type Said } from './host';
import type { Doc } from './find';
import type { Meaning } from './meaning';
export type { Knows, Said };
/** Whether a question is about the app, from what the host answers at once. */
export declare const aboutApp: (q: string) => boolean;
/** The same, waiting for a host that answers with a promise (an app running MindBot in a worker). */
export declare const aboutAppAsync: (q: string) => Promise<boolean>;
export declare const askApp: (q: string, k: Knows, extra?: Doc[], m?: Meaning | null) => Promise<Said | null>;
