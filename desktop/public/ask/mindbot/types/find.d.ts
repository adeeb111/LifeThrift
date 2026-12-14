import { type Meaning } from './meaning';
export interface Doc {
    path: string;
    name: string;
    modified?: number; /** how much more this entry counts (an everyday command over a rare one) */
    boost?: number; /** which version of an open file this is (it has no date of its own) */
    rev?: string; /** answers only when it has every word of the question (the built-in packs: general text that would fit too much) */
    strict?: boolean;
    units: {
        where: string;
        page?: number;
        text: string;
    }[];
}
export interface Passage {
    path: string;
    name: string; /** the file's version (when it last changed), so an answer can tell when its source has changed since */
    modified?: number;
    where: string;
    page?: number;
    text: string;
    score: number;
    covered: number; /** the share of the question's weight it holds: its rare words count most (0 to 1) */
    sure?: number; /** every word of the question is in it, or its source answers only then */
    all?: boolean;
    strict?: boolean; /** the rarest word it shares with the question, 0 to 1 */
    rare?: number;
    hits?: number; /** words matched as written, not by a spelling guess */
    exact?: number; /** the question names it: a word of its title is in the question */
    named?: boolean; /** how near in meaning (0 to 1), with the meaning model */
    near?: number; /** how near its nearest sentence is */
    line?: number; /** words asked that it has only as a spelling guess or another word: [asked, found] */
    readAs?: [string, string][]; /** words asked that only its file's name or title has, not the passage (H3-56) */
    inName?: string[];
}
export declare function terms(text: string): string[];
/** A word's root, for telling forms of one word apart from other words: "plumber", "plumbing" and "plumb" are one;
 *  "ends" and "end" are one. Only to match forms already in the files, never to read a word as another. */
export declare function rootOf(w: string): string;
/** A word without its ending, so "invoices", "invoiced" and "invoicing" are found as one. */
export declare function stem(w: string): string;
export declare class Counts {
    private readonly v;
    private readonly ids;
    private readonly n;
    private constructor();
    static of(words: string[]): Counts;
    get size(): number;
    private at;
    get(w: string): number | undefined;
    has(w: string): boolean;
    keys(): IterableIterator<string>;
    /** Each word, without making an iterator (the count of every word in every piece, on every question). */
    eachWord(fn: (w: string) => void): void;
    [Symbol.iterator](): IterableIterator<[string, number]>;
}
/** What the folder index (folder-index.ts) knows of all its files, for scoring a question over only the few files it
 *  loaded: how many pieces it has and their total length, the words the question may use (in the order they were first
 *  indexed) with how many pieces hold each, and the paths of the files it loaded. With it, a passage scores exactly as
 *  it would with every file of the index loaded. */
export interface Corpus {
    N: number;
    len: number;
    df: Map<string, number>;
    paths: Set<string>;
}
/** Sets (or clears, with null) the folder index's figures for the turn being answered. */
export declare const useCorpus: (c: Corpus | null) => void;
/** The pieces of a file as the search reads them: where each is, its text, its words and their counts, its length in
 *  words (the folder index keeps these on disk). */
export declare const pieces: (d: Doc) => {
    where: string;
    page?: number;
    text: string;
    tf: Counts;
    len: number;
}[];
/** Every word whose first letter a question word may lead the search to (itself, the words that ask the same thing,
 *  and words your own files use with it), so the folder index can load just those pages of its word list. */
export declare function reach(q: string): string[];
/** The words of the files each word of the question is matched to (itself, a spelling fix, words that ask the same,
 *  and learned related words with their weight), from the files' word list `df` (in the order first seen). */
export declare function groupsOf(qs: string[], df: Map<string, number>): {
    each: string[][];
    fixed: [string, string][];
    lw: Map<string, number>;
    sw: Set<string>;
    as: Map<string, string>;
};
/** The thing a "what is the …" question asks for: the last word of what it names, before "for", "of", "in" or a time
 *  ("the wifi password for the office" asks for a password, review 1, H3-3). It names the kind of answer, and a file
 *  need not say it ("what is the deadline" is answered by "Submit by 3 June", MB-T13), so it alone never makes lines
 *  "not the answer": only with lines that label some other field (lanes/search.ts); in a search it weighs nothing when no file has it
 *  (retrieve). */
export declare function whatHead(question: string): string | undefined;
export declare function retrieve(docs: Doc[], question: string, k?: number, m?: Meaning | null, corpus?: Corpus | null): Passage[] & {
    fixed: [string, string][];
    absent: string[]; /** what the search could not do, to be said with the answer (review 1, H1-29) */
    limits?: string[];
};
/** Passages this near in meaning are worth showing; this near, they are taken as the answer. */
export declare const NEAR_LOW = 0.45, NEAR_SURE = 0.6, NEAR_LINE = 0.52;
/** Whether a search of these files is by meaning as well as by words: with a meaning model, and not past
 *  MEANING_MOST pieces (then it is by words only, and should say so). */
export declare const byMeaning: (docs: Doc[], m?: Meaning | null) => boolean;
/** Working memory in use, in bytes. */
export declare const ramUsed: () => {
    pieces: number;
    meaning: number;
};
export declare function freeRam(): void;
/** The budgets of the two caches, in bytes (the memory governor lowers them under pressure and puts them back). */
export declare function capRam(pieces: number, meaning: number): void;
/** Works out the meaning of every piece ahead of the first question, a few hundred at a time so the window stays
 *  responsive (the Linux pack is searched by words only). */
/** Reads the facts of every piece of the files once, in small steps (the learner, while the app is open), so a question
 *  later finds them read. */
export declare function warmFacts(docs: Doc[], pause: () => Promise<unknown>): Promise<void>;
export declare function warmMeaning(docs: Doc[], m: Meaning): Promise<void>;
/** True when the passages hold enough of the question to answer from. */
/** A passage that answers: enough of the question's weight, more than one shared word unless that word is rare, and
 *  every word when it is from a built-in pack. A file's name alone is never an answer. */
export declare function answers(p: Passage): boolean;
export declare const enough: (ps: Passage[]) => boolean;
/** How much of the question's weight the best passage must hold to be an answer: less, and it is "not found". */
export declare const SURE = 0.55;
/** The files a request is about ("all March invoices", "the Acme contracts"), by their names and words. */
export declare function filesAbout(docs: Doc[], subject: string): Doc[];
export interface Answer {
    found: boolean;
    text: string;
    cites: Passage[];
    from: 'model' | 'files' | 'none';
    fixed: [string, string][];
    note?: string;
}
/** A page's text with its headings kept apart: a short line of a few words with no stop, before more text, ends
 *  there ("Chapter 3" and "The Railway" are not part of the sentence after them). Then one line. */
export declare function headingsApart(text: string): string;
export declare function sentencesOf(t: string): string[];
/** Without a model: the sentences of the best passages that hold most of the question's words, as they are written in
 *  the file. Nothing is made up; at worst it is the wrong sentence, and its file and page are right under it. */
export declare function quoteAnswer(question: string, ps: Passage[], m?: Meaning | null): Answer;
/** Every quoted line in an answer ("...", "...") must be in a passage it cites, word for word (spacing and case aside). */
export declare function quotesHold(answer: string, cited: Passage[]): boolean;
/** Every value in an answer must be in a passage it cites, with its sign and currency; and when a cited line labels a
 *  value for what was asked ("Monthly rent: $1,500"), the answer's value must be that one, not another field's (facts.ts).
 *  Amounts and dates are where a model goes wrong. */
export declare function grounded(answer: string, cited: Passage[], question?: string): boolean;
/** The second check reads meaning, not only numbers (review 1, H3-5): every name the answer gives is in a passage it
 *  cites; two names said in one order ("Acme owes Beta") are not the passages' other order ("Beta owes Acme"); and a
 *  sentence does not say "not" where every passage line it rests on says the opposite. */
export declare function meaningHolds(answer: string, cited: Passage[]): boolean;
export declare function inFull(text: string): string;
export declare const ANSWER_SCHEMA: {
    type: string;
    additionalProperties: boolean;
    required: string[];
    properties: {
        found: {
            type: string;
        };
        answer: {
            type: string;
            maxLength: number;
        };
        cites: {
            type: string;
            maxItems: number;
            items: {
                type: string;
                minimum: number;
                maximum: number;
            };
        };
    };
};
/** A model's answer past the length allowed ends at its last whole sentence, or word, with "…", never mid-word as if whole. */
export declare function cutAt(text: string, max: number): string;
/** With a model on this PC: it writes the answer from the passages, then the answer is checked against them (each
 *  cited passage exists, each number is in one of them). An answer that fails the check is not shown; the quoted one
 *  is, with a note. */
export declare function answer(question: string, all: Passage[], ask?: (system: string, user: string, schema: object) => Promise<string | null>, m?: Meaning | null, role?: string, o?: {
    before?: string;
    passages?: number;
    length?: 'short' | 'normal' | 'long';
}): Promise<Answer>;
export type Intent = 'ask' | 'act' | 'find' | 'hello' | 'help';
/** A question to answer, files to find, something to do with files, or a greeting. Doing wins when the message asks for
 *  bricks ("combine...", "make ... searchable"); a question shape wins otherwise. */
export declare function intent(text: string, hasSteps: boolean, doing?: RegExp): Intent;
export { DOING_WORDS, doingPattern, DOING_VERBS } from './words';
/** The part of a request that names which files ("put all March invoices in one sheet" -> "march invoices"): what is
 *  left once the doing words are taken out. */
export declare function subjectOf(text: string, brickWords: Set<string>): string;
