import { type Doc, type Corpus } from './find';
import { type Knows } from './app-knows';
import type { AskBook, BookReply } from './book-ask';
import { type State, type Check } from './evidence';
import { type Comparison } from './compare';
import { type Meaning } from './meaning';
import { type Facts } from './ontology';
import type { Here } from './here';
import type { WorkStep, Kind, Offer } from './host';
export interface Cite {
    path: string;
    name: string;
    where: string;
    page?: number; /** the file's version when it was cited */
    ver?: number; /** what the file is and holds ("Invoice · Acme Ltd · $3,100.00 · 4 Mar 2026") */
    facts?: string; /** the line the answer came from, to mark when the file opens */
    quote?: string; /** text a reader may not see on that page */
    hidden?: 'invisible' | 'white' | 'aimed';
}
export type Reply = ({
    kind: 'answer';
    text: string;
    cites: Cite[];
    from: 'model' | 'files';
    fixed: [string, string][];
    note?: string;
    state?: State;
    checks?: Check[];
} | {
    kind: 'compare';
    cmp: Comparison;
}
/** an explanation, one step at a time (steps.ts): `shown` steps are on screen, Next shows one more */
 | {
    kind: 'steps';
    text: string;
    steps: string[];
    shown: number;
    cites: Cite[];
} | {
    kind: 'multi';
    parts: {
        q: string;
        reply: Reply;
    }[];
} | {
    kind: 'none';
    text: string;
    addFolders?: boolean; /** offer to choose a model */
    pickModel?: boolean;
} | {
    kind: 'files';
    text: string;
    files: Cite[]; /** how many fit, when more than are listed */
    total?: number;
} | {
    kind: 'plan';
    name: string;
    asked: string;
    steps: WorkStep[];
    labels: string[];
    files: Cite[];
    attached: boolean;
    questions: string[];
    notes: string[];
    fixed: [string, string][];
} | {
    kind: 'calc';
    formula: string;
    result: string;
} | BookReply | {
    kind: 'sum';
    totals: [string, number][];
    rows: (Cite & {
        amount: string;
    })[];
    without: Cite[]; /** the same invoice found again (another copy, or sent twice): counted once */
    twice?: Cite[]; /** added up what is still owed (balance lines), not what was billed */
    owed?: boolean; /** asked what is owed: files with no balance line, their total counted */
    noBalance?: Cite[]; /** invoices whose lines do not add up (quantity × price, or the lines against the subtotal) */
    mismatch?: (Cite & {
        why: string;
    })[];
} | {
    kind: 'taught';
    term: string;
    means: string;
    ok: boolean;
} | {
    kind: 'went';
    title: string;
    page: number;
} | {
    kind: 'summary';
    title: string;
    lines: {
        text: string;
        page: number;
    }[];
    from: 'model' | 'files';
    file: string; /** a file of your folders (not the open one), and where each line is in it */
    path?: string;
    at?: string[];
} | {
    kind: 'about';
    model: boolean;
    meaning: boolean; /** the model chosen, and whether text sent to it leaves this PC */
    name?: string;
    leaves?: boolean; /** what it is, in the host's words (Host.about), else MindBot's own: every screen can show it */
    text: string;
} | {
    kind: 'written';
    action: string;
    label: string;
    text: string;
    short: boolean;
    replace: boolean; /** numbers that differ from the text it came from ("1,500 → 1,600") */
    changed?: string;
} | {
    kind: 'hits';
    query: string;
    hits: {
        k: number;
        page: number;
        before: string;
        match: string;
        after: string;
    }[];
    total: number;
    file: string;
} | {
    kind: 'tools';
    tools: {
        id: string;
        label: string;
        about: string;
    }[];
} | {
    kind: 'say';
    text: string; /** what you told Ask, to take back with Undo: the card, and what it was before */
    undo?: {
        q: string;
        prev?: {
            a: string;
            year?: number;
        };
    };
} | {
    kind: 'ranked';
    op: import('./ontology').Op;
    basis?: 'paid' | 'billed'; /** files that do not say whether they were paid: left out of what was paid */
    unknown?: Cite[];
    least?: boolean; /** the plan, step by step, as it was carried out */
    steps: string[];
    rows: {
        label: string;
        value: number;
        currency: string;
        files: Cite[];
    }[];
} | {
    kind: 'shell';
    line: string;
    code: number;
    out: string;
    err: string;
} | {
    kind: 'noticed';
    id: string;
    rule: import('./notice').Rule;
    text: string;
    cites: Cite[]; /** what you said of it: useful, not useful, or its kind muted */
    done?: 'useful' | 'dull' | 'muted';
} | {
    kind: 'tips';
} | {
    kind: 'learned';
    seen: number;
    names: {
        name: string;
        files: Cite[];
    }[];
    repeated: {
        line: string;
        files: number;
    }[];
}) & {
    lead?: string; /** up to three short messages to send next with one tap (style.ts: nextSteps) */
    next?: string[]; /** the folder where Ask's words wait to be translated (shown with a button to open it) */
    langDir?: string; /** something the app can run next (Host.measure's offer): a button; the app runs it, and only when it is pressed */
    offer?: Offer;
};
export interface Msg {
    id: string;
    who: 'me' | 'pb';
    at: number;
    text?: string;
    reply?: Reply;
    files?: string[]; /** how the reply was worked out, step by step, and how long it took */
    why?: string[];
    ms?: number; /** the model that was chosen when it was answered, and whether text sent to it leaves this PC */
    via?: {
        name: string;
        leaves: boolean;
    }; /** a word this question may teach (asked again in other words): offered, kept only on Yes */
    learned?: {
        term: string;
        means: string;
        kept?: boolean;
        declined?: boolean;
    };
}
export interface Sources {
    /** The research engine, asked in the pipeline's "learned" stage (index.ts sets it when the app runs one). */
    research?: {
        ask(text: string): Promise<Reply | null>;
    };
    /** The indexed files (Your files ▸ Folders). */
    docs(): Promise<Doc[]>;
    /** The folder index on disk (folder-index.ts FolderIndex), beside or instead of docs(): a question loads only the
     *  files that may answer it (and every file only for a question about all of them, such as a sum of invoices),
     *  scored as if every file were loaded. */
    index?: {
        around(question: string, o?: {
            files?: number;
        }): Promise<{
            docs: Doc[];
            corpus: Corpus | null;
        }>;
        all(): Promise<Doc[]>;
        /** How many files the index holds. Without it, all() is read once when a question finds nothing, to tell "none of
         *  your files fits" from "no folders are indexed". */
        size?(): number | Promise<number>;
    };
    /** Files given with this message, if any. */
    attached: {
        name: string;
        bytes: Uint8Array;
    }[];
    kinds?: Partial<Record<Kind, number>>;
    /** A model may write answers and flows (both are checked): the one chosen in Settings ▸ Intelligence. */
    model: boolean;
    /** The model chosen, and whether text sent to it leaves this PC: said when asked "are you online?". */
    via?: {
        name: string;
        leaves: boolean;
    };
    /** The last few messages of this chat, so a model follows the conversation ("and the one before that?"). */
    before?: string;
    /** Ask's languages folder: writes the English words to translate there, and reads the translations back. */
    languages?: (template: string) => Promise<{
        dir: string;
        files: [string, string][];
    }>;
    /** Stops reading your folders and forgets what was read ("forget my files"); how many folders were let go. */
    forgetFiles?: () => Promise<number>;
    /** The folders being read, and how to let one go and forget what was read from it ("forget Downloads"). */
    folders?: () => string[];
    forgetFolder?: (folder: string) => Promise<number>;
    /** Looks for new or changed files in your folders now ("check my files"). */
    check?: () => void;
    /** How far the reading of your folders is, while it runs (null when the index is ready). */
    preparing?: () => {
        done: number;
        total: number;
    } | null;
    /** Runs a line in the Terminal (its commands, files and limits): "$ grep -i total *" typed in Ask. */
    shell?: (line: string) => Promise<{
        code: number;
        out: string;
        err: string;
    }>;
    /** The question asked just before, for a follow-up ("and the deposit?", "what about last year?"). */
    prev?: string;
    /** the kind of Ask's reply before this message ("wow" after an answer is about the answer) */
    lastKind?: string;
    /** Passages a model is given for one answer (6 unless said), and how long its answers are. */
    passages?: number;
    length?: 'short' | 'normal' | 'long';
    /** `stop`: aborted when the answer is no longer wanted (the wait ran out): the request is stopped, not left running. */
    ask?: (system: string, user: string, schema: object, stop?: AbortSignal) => Promise<string | null>;
    /** The steps of the last plan in this chat, for "also add page numbers". */
    last?: WorkStep[];
    /** The meaning model shipped with the app (null in the browser, or a build without it). */
    meaning?: Meaning | null;
    /** What PDFBrick knows besides your files: its own tools, how files work, Linux commands (packs.ts). */
    packs?: () => Promise<Doc[]>;
    /** PDFBrick's own documents and code, for questions about PDFBrick (app-knows.ts). */
    app?: () => Promise<Knows>;
    /** The workbooks a question may be about: the one open in Sheets, and indexed ones it names. */
    books?: (text: string) => Promise<AskBook[]>;
    /** A file's bytes, to look for text a reader cannot see before passages go to a model. */
    read?: (path: string) => Promise<Uint8Array>;
    /** The text of an attached PDF's pages. */
    pdfText?: (bytes: Uint8Array) => Promise<string[]>;
    /** The file open now, and the page being read (from 0): for "go to chapter 2", "summarize this chapter". */
    here?: Here & {
        current: number;
    };
    /** Where the steps of working out the reply are written, to show as "how I got this". */
    why?: string[];
    /** false: answer the text as one question (a part of a longer one). */
    whole?: boolean;
    /** How long to wait for the model (ms); 180 s unless said, as long as the app waits for a model on this PC. */
    wait?: number;
    /** Find in the open file (the reading bar's search): its hits, marked on the pages. */
    findHere?: (q: string) => Promise<{
        k: number;
        page: number;
        before: string;
        match: string;
        after: string;
    }[]>;
    /** The tools whose names fit (the search box's tool list). */
    tools?: (q: string) => {
        id: string;
        label: string;
        about: string;
    }[] | Promise<{
        id: string;
        label: string;
        about: string;
    }[]>;
    now?: Date;
}
/** "hi" alone, or an empty message: the host's own words (Host.words.hello), else a line that names no app. */
export declare const HELLO = "Hi. What can I help with?";
/** "what did I tell you" with nothing told: the host's own words (Host.words.nothingTold), else MindBot's. */
export declare const NOTHING_TOLD = "Nothing yet. Tell me your name, something to remember, or a date.";
export declare const NO_INDEX = "No folders are indexed yet. Add the folders with your files, then ask again.";
export declare const NOT_FOUND = "I couldn't find that in your files.";
/** A question with something to do after it ("what is the total for Acme invoices, make them smaller"): the question
 *  and the doing part, or null. */
export declare function mixedAsk(text: string): {
    q: string;
    act: string;
} | null;
/** "no, I meant Ghana": the question before about that instead, when it is a correction and no other reading took it. */
export declare function correctedTo(prev: string, text: string): string | null;
/** "how big is it?" after a question that named two things ("how far is Lyon from Turin?"): which one, asked, rather
 *  than taking the last. Null when "it" is not asked about or the question before named one thing or none. */
export declare function itWhich(prev: string, text: string): string | null;
export declare function followUp(prev: string, text: string): string | null;
export declare const FILES_WAIT_MS = 4000;
export declare function respond(text: string, given: Sources): Promise<Reply>;
/** A message of one made-up word: a single letter, or letters with no vowel, a long run of consonants, or a row of
 *  the keyboard ("asdf", "qwerty", "zxcvb"). */
export declare function gibberish(text: string): boolean;
/** "Invoice · Acme Supplies Ltd · $3,100.00 · 4 Mar 2026" */
export declare function factLine(f: Facts, /** the file, to add its bill's stage when the connections show one ("Paid · receipt-12.pdf") */ path?: string): string;
export declare const MODEL_WAIT = 180000;
export declare const waited: (src: Sources, late?: () => void) => Sources['ask'];
/** The clock asked for, as the whole message: 0 for now, 1 for tomorrow, -1 for yesterday; null when it is not. */
export declare function clockAsked(text: string): number | null;
/** A question about Ask itself: how it works, whether it is online or an AI ("how does Ask <the app's name> work"). */
export declare const aboutMe: (q: string) => boolean;
export declare function thread(): Msg[];
/** Kept under its budget (memory.ts): the oldest messages go first. */
export declare function keep(l: Msg[]): void;
export declare function clearThread(): void;
