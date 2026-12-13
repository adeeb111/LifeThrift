import type { Doc, Passage } from './find';
import type { Meaning } from './meaning';
/** A step of a workflow the app can run (PDFBrick: a brick and its settings). */
export interface WorkStep {
    step: string;
    [k: string]: unknown;
}
/** A kind of file the app knows (PDFBrick: pdf, image, docx…). */
export type Kind = string;
/** What the app knows about itself: its help pages, code, commands and packages. */
export interface Knows {
    docs: {
        file: string;
        name: string;
        parts: [string, string][];
    }[];
    code: unknown[];
    commands: [string, string][];
    packages: string[];
}
export interface Said {
    text: string;
    cites: Passage[]; /** a list or a fact of the app's own: not for a model to word again */
    plain?: boolean;
}
export interface Context {
    kinds?: Partial<Record<Kind, number>>;
    last?: WorkStep[];
    lessons?: {
        word: string;
        brick: string;
    }[];
}
export interface Understood {
    steps: WorkStep[];
    heard: {
        said: string;
        brick: string;
    }[];
    fixed: {
        said: string;
        word: string;
    }[];
    questions: string[];
    notes: string[];
    name: string;
    followUp: boolean;
    /** false: these steps act on the app itself (run a check, change a setting), so no files are looked for or asked
     *  for. Without it, as `Host.actsOnFiles` says. */
    files?: boolean;
    /** true: the app reads the text as a problem with what it looks after, so `measure` is asked even when MindBot's
     *  own reading did not see a problem in it */
    problem?: boolean;
}
/** What the app measured for a problem it was told about (Host.measure): its own figures, worded by the app. */
export interface Measured {
    /** one short line first: what the figures say ("Your line is fine; the Wi-Fi signal is weak.") */
    lead?: string;
    /** the figures and what they mean, one a line, shown as they are (never reworded, never kept) */
    lines: string[];
    /** a longer check the app can run next to learn more: shown as a button (Reply `offer`), run only by the app and
     *  only when the person presses it; never run from chat */
    offer?: Offer;
}
/** Something the app can run for the person, by its own name for it (`call`), with the words for its button. */
export interface Offer {
    call: string;
    label: string;
}
/** What MindBot gives `measure` besides the question. */
export interface MeasureContext {
    /** the question before this one, for "and now?" or "still slow" */
    prev?: string;
    /** why `measure` was asked: MindBot read a problem in the words ('words'), the app's `understand` said so ('app'), or
     *  nothing else took the statement and the app may know it as one of its problems in its own words ('last': MindBot
     *  read no problem in it; Topogram pilot MB-T11) */
    by: 'words' | 'app' | 'last';
}
export interface AskBook {
    name: string;
    path?: string;
    modified?: number;
    sheets: unknown[];
    at?: number;
}
export interface BookReply {
    kind: 'book';
    book: string;
    path?: string;
    ver?: number;
    sheet?: string;
    title: string;
    value?: string;
    formula?: string;
    rows?: [string, string][];
    of?: number;
    notes: string[];
    from: 'files' | 'model';
}
export type Hidden = 'invisible' | 'white';
/** A procedure of the app's, as "how do I …?" may answer it (developmental/plan.ts). It is only planned and told,
 *  never run from chat. */
export interface HowTo {
    /** what it does, in the app's words ("export a report"): matched against the question */
    title: string;
    /** a developmental/plan.ts Procedure; checked before it is used, and skipped when it isn't valid */
    procedure: unknown;
    /** what holds at the end; without it, what its last step changes */
    goal?: {
        fact: string;
        holds: boolean;
    }[];
    /** what holds at the start */
    start?: string[];
    /** each step's plain words, by step id; without one, the step's tool is named */
    labels?: Record<string, string>;
}
/** A question about the person's own money, as money.ts read it. The app works it out with its own numbers. */
export interface MoneyQuestion {
    kind: 'spend' | 'afford' | 'due' | 'refund' | 'goal' | 'sent-home';
    /** the question as asked, for anything the reading missed */
    said: string;
    /** an amount in it, in hundredths; currency '$' is dollars of an unknown country, null is none said */
    amount?: {
        minor: number;
        currency: string | null;
    };
    /** the stretch of time it names (to is exclusive), and how it was said ("last month") */
    from?: Date;
    to?: Date;
    when?: string;
    /** what it is about, in the person's words ("coffee", "groceries", "the car"): matched to the app's own categories */
    about?: string;
}
/** The app's answer: short and exact. MindBot words it as answer, then up to three reasons, then the check. */
export interface MoneySaid {
    /** the short answer first ("$412.30 on eating out last month.") */
    answer: string;
    /** why, each a short line ("$190 at 6 coffee shops", "up $40 on October") */
    why?: string[];
    /** a line for anything the person should check ("2 payments aren't sorted yet.") */
    check?: string;
}
/** What MindBot asks a teacher for, about something it was asked to study: an explanation, examples, exceptions,
 *  counterexamples, or the answer to a question it couldn't answer. `known`: what it was taught about it already. */
export interface TeachRequest {
    want: 'explain' | 'examples' | 'exceptions' | 'counterexamples' | 'answer';
    about: string;
    question?: string;
    known: string[];
}
/** A teacher (an MCP server, a model, a person, a book): any of them can be asked for anything, and its answer is plain
 *  sentences. Nothing a teacher says is kept until enough of them agree and it passes MindBot's own check (lessons.ts). */
export interface Teacher {
    name: string;
    ask(req: TeachRequest, signal: AbortSignal): Promise<string>;
}
export interface Host {
    /** The app's own name ("PDFBrick"): "can PDFBrick …", "how does Ask PDFBrick work" are then read as about the app,
     *  as "this app" and "the app" always are. MindBot names no app of its own. */
    name?: string;
    /** The languages MindBot may answer, by code ("en", "fr", "es"…). A message plainly written in another one gets
     *  `words.otherLanguage` (or "I only understand English.") and nothing else is done with it. Without it, every
     *  message is read as it is. */
    languages?: string[];
    /** Kinds of detail that are what the app is about, so they are not private in it and answers show them as the files
     *  have them: a network app's 'IP address', 'MAC address', 'host name'. Keys and passwords are never shown, listed
     *  here or not. Without it, every kind is private unless the question asks for it (private.ts). */
    notPrivate?: ('IP address' | 'MAC address' | 'host name' | 'serial number' | 'email address' | 'phone number')[];
    /** The app's own words for MindBot's few fixed lines. Each is optional: without it, MindBot's own line, which names
     *  no app and no kind of file. {addr} in a line is what the person asked to be called. */
    words?: {
        /** a greeting with nothing else ("hi"), and an empty message; default "Hi. What can I help with?" */
        hello?: string;
        /** "what did I tell you" when nothing was told; default "Nothing yet. Tell me your name, something to remember,
         *  or a date." */
        nothingTold?: string;
        /** a message in a language not in `languages`; default "I only understand English." (the languages named) */
        otherLanguage?: string;
        /** the app's own name and product words ("PDFBrick", "brick", "guide"): never read as what a file is about, so a
         *  file named after the app is not found by its name (find.ts). The app's `name` always counts. */
        own?: string[];
    };
    /** The app's thread was held 3 s or more while MindBot was working (pace.ts): for a line in the app's hang.log. */
    onHang?(h: {
        lateMs: number;
        doing: string;
        at: number;
    }): void;
    /** Stop reading a folder ("forget Downloads"): the app removes it from the folders it reads. */
    dropFolder?(folder: string): void | Promise<void>;
    /** Heavy work run by the app in a process it can end, with the operating system's limits (docs/ARCHITECTURE.md F):
     *  a study pass now, big indexing later. The app starts a process that calls MindBot's `runJob(job)` (index.ts) on
     *  the same store and resolves with what it returns; ending the process gives every byte back. Without it, MindBot
     *  runs the job in a worker it ends after the pass, watched by its governor. */
    run?(job: HeavyJob, limits: {
        heapMb: number;
        ms: number;
    }): Promise<unknown>;
    /** teachers to study with ("study Tambers"); none: it learns only from you */
    teachers?: Teacher[];
    /** what it says when asked what it is ("what's this", "what can you do") */
    about?: string;
    /** false: nothing of the conversation itself is kept between visits (what you tell it to keep still is); the
     *  default keeps a masked record for 30 days, so it can pick up where you left off */
    keepConversation?: boolean;
    /** what it says when asked what it can do ("what can you do", "help") */
    help?: string;
    /** the name of the app's screen that lists what you told it to keep ("Memory"); without one, replies say how to
     *  take things back by talking instead */
    memory?: string;
    /** the app's map: its features, their old names and the words people use for them (app-map.ts) */
    appMap?(): AppFeature[] | Promise<AppFeature[]>;
    /** the app's own knowledge: is this question about the app, and its answer */
    aboutApp?(q: string): boolean | Promise<boolean>;
    askApp?(q: string, k: Knows, extra: Doc[], m?: Meaning | null): Promise<Said | null>;
    /** questions about the app's source code, and the system text a model gets for them */
    aboutCode?(q: string): boolean;
    devSystem?: string;
    /** a request to do something, read as a workflow of the app's steps. When it gives steps and the text has a doing
     *  word (`doingWords`) and isn't a question about it, the reply is a `plan` of those steps for the app to run. */
    understand?(text: string, ctx: Context): Promise<Understood>;
    /** The words that ask the app to do something ("run", "switch", "merge"). Without them, MindBot's own list:
     *  the common ones (run, start, test, check, switch, talk, set, change…) and PDFBrick's file verbs (merge,
     *  compress, rotate…). Steps from `understand` become a plan only when the text has one of these words. */
    doingWords?: string[];
    /** false: the app's steps never take files (it runs checks, changes its settings), so a plan never looks for files
     *  or asks which ones. On unless false (PDFBrick's steps work on files). */
    actsOnFiles?: boolean;
    /** A problem with what the app looks after, said in any words ("my internet is really slow today", "is it my router
     *  or my isp", "teams calls keep freezing"): the app measures it now and says what its figures show, or null when
     *  the problem isn't one it can measure (then MindBot answers as it would without this hook). Asked when MindBot
     *  reads the text as a problem or a what's-wrong question (trouble.ts), or `understand` marks it `problem`. Its
     *  lines are the reply; what MindBot knows of such problems follows them. Never asked for small talk, facts,
     *  definitions or requests to do something. */
    measure?(question: string, ctx: MeasureContext): Promise<Measured | null>;
    propose?(text: string, ctx: Context, o: {
        model?: boolean;
        ask?: (system: string, user: string, schema: object) => Promise<string | null>;
    }): Promise<Understood & {
        from: 'memory' | 'model' | 'rules';
    }>;
    labelOf?(id: string): string | Promise<string>;
    findTools?(q: string): {
        id: string;
        [k: string]: unknown;
    }[] | Promise<{
        id: string;
        [k: string]: unknown;
    }[]>;
    /** reading files the app knows into text units */
    textUnits?(name: string, bytes: Uint8Array): {
        where: string;
        page?: number;
        text: string;
    }[] | Promise<{
        where: string;
        page?: number;
        text: string;
    }[]>;
    /** spreadsheets: workbooks and questions about them */
    books?: {
        isBook(name: string): boolean | Promise<boolean>;
        readBook(name: string, bytes: Uint8Array): unknown[] | Promise<unknown[]>;
        askBooks(q: string, books: AskBook[], o: {
            now?: Date | number;
            ask?: unknown;
            note: (s: string) => void;
        }): Promise<BookReply | null>;
    };
    /** a spreadsheet formula worked out exactly ("=SUM(3,4)" → "7"), or null */
    calculate?(formula: string): string | null | Promise<string | null>;
    /** the meaning model's files (tokenizer.json, model.safetensors), when the app ships them */
    meaningFile?(name: string): Promise<ArrayBuffer>;
    /** pages of a PDF with text a reader may not see */
    hiddenPages?(bytes: Uint8Array, pages: number[]): Promise<Map<number, Hidden>>;
    /** MindBot is a side feature: true while the app is busy (a long job, a large file open, the person working), and
     *  indexing stops and waits. A hook that throws counts as busy. */
    busy?(): boolean;
    /** The app's own check that a file's data is on this device (true), is not (false: a cloud-only placeholder, a
     *  network file), or is unknown (undefined). It must not open the file. Without it, MindBot uses what the listing
     *  says, and skips a file when unsure (developmental/restraint.ts). */
    isLocal?(path: string): boolean | undefined;
    /** The app's procedures, for "how do I …?" and "what are the steps to …?" (planned to the goal and told, never
     *  run from chat). */
    procedures?(): HowTo[];
    /** Lets indexing run in the background (still gently and rarely). Off unless true: without it, MindBot indexes
     *  only when the app asks for a manual pass. */
    backgroundIndexing?: boolean;
    /** The machine MindBot runs on, as the app can see it (os/env.ts Machine without `from`): memory in all and free,
     *  CPUs, the OS, the busiest processes. Used to hold back when the machine is short of memory, and to answer "how
     *  much memory do I have?" and "what is using my memory?". Without it, what Node or the browser lets it see. */
    environment?(): Promise<Omit<import('./os/env').Machine, 'from'> | null> | Omit<import('./os/env').Machine, 'from'> | null;
    /** Questions about the person's own money (LifeThrift): spend, afford, due, refund, goal, sent home. The app works
     *  them out with its own sums, in whole cents, and says null when it can't. Without it, such questions are not
     *  taken: MindBot never estimates someone's money. */
    money?(q: MoneyQuestion): Promise<MoneySaid | null>;
}
export declare const setHost: (h: Host) => void;
export declare const host: () => Host;
/** One feature of the app, as the person may name it. */
export interface AppFeature {
    /** the name the app uses now, e.g. "AdeeboShell" */
    name: string;
    /** names it had before, e.g. "Terminal" */
    aka?: string[];
    /** words people use for it, e.g. "command line" */
    words?: string[];
    /** one plain line on what it does */
    what?: string;
}
/** A heavy job MindBot hands to the app (Host.run) */
export interface HeavyJob {
    kind: 'study';
    space: string;
    slices: number;
    deep: boolean;
    now?: number;
}
