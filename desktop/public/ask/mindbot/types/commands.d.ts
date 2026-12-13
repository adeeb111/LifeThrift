import { type Doc, type Passage } from './find';
import { type Meaning } from './meaning';
/** The examples that do what is asked, best first (three at most); none when nothing fits well enough. */
export declare function commandsFor(question: string, docs: Doc[], m?: Meaning | null): Passage[];
