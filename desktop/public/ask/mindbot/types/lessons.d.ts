import { type RelProp } from './relprops';
import type { Teacher } from './host';
interface Told {
    said: string;
    at: number;
    /** who taught it: absent for you; a teacher's name for what a teacher taught and enough of them agreed on */
    src?: string[];
}
/** A fact (q "one": about one named thing) or a rule about a kind (q "all"), or a limit ("notall": not every one). */
export interface Claim extends Told {
    q: 'one' | 'all' | 'notall';
    s: string;
    ss: string;
    /** relation: "isa", "be" (a property), a verb's base form, with its modal ("can fly") */
    v: string;
    /** the verb as a base form, as said ("need", "run"); "" for "isa" and "be" */
    vl: string;
    o: string;
    os: string;
    why?: string;
    whys?: string;
    /** only for those of the kind that are so ("that are sick", "with white tails", "in Pell"): the words' stems */
    r?: string[];
    /** only so when this holds ("Gruffins can fly if it is warm"), or always so unless it holds (`unless`) */
    if?: string;
    unless?: boolean;
    /** "most": so for most of the kind, not all: a member probably is */
    most?: boolean;
    /** how often, as said ("sometimes", "usually", "often"): never dropped, so "birds sometimes fly" is no rule */
    freq?: string;
    /** "only": this and nothing else of the relation ("Alpha only eats fish": not meat) */
    only?: boolean;
    /** said of the past ("flew", "has flown", "was"): not an answer to what holds now, nor the other way */
    past?: boolean;
    neg: boolean;
}
export interface Cause extends Told {
    c: string[];
    cs: string;
    e: string[];
    es: string; /** only while this holds ("when the safety system works") */
    w?: string;
}
/** what to do when (`k` absent), before doing something ("before"), after it ("after"), or how to tell it worked
 *  ("check": `a` is the sign) */
export interface Advice extends Told {
    c: string[];
    cs: string;
    a: string;
    k?: 'before' | 'after' | 'check';
}
export interface Steps extends Told {
    g: string[];
    gs: string;
    steps: string[];
}
export interface Pref extends Told {
    a: string;
    b?: string;
    sign: 1 | -1;
}
/** something that held and no longer does ("Dorrin used to guard the gate"): `base` is it said as if it still held */
export interface Was extends Told {
    base: string;
    bc: string[];
}
/** something tried and how it went ("I trimmed the wick and it did not help"); `ok` null: not said ("I already tried
 *  restarting it"); `ctx`: what it was tried for */
export interface Tried extends Told {
    act: string;
    ac: string[];
    ok: boolean | null;
    ctx: string[];
}
/** one thing like another ("a Brindle is like a Morrow"): what holds for one may hold for the other, never surely */
export interface Like extends Told {
    a: string;
    as: string;
    b: string;
    bs: string;
}
/** a teacher's sentence not yet accepted: who said it, and why it waits */
export interface Pending {
    said: string;
    at: number;
    src: string[];
    why: string;
}
/** what was replaced or revoked, and by what */
export interface Revision {
    said: string;
    at: number;
    by: string;
    src?: string[];
}
/** a question it could not answer, kept so it knows its own gaps */
export interface Gap {
    q: string;
    at: number;
}
export interface Book {
    claims: Claim[];
    causes: Cause[];
    advice: Advice[];
    steps: Steps[];
    prefs: Pref[];
    was: Was[];
    tried: Tried[];
    likes: Like[];
    pending: Pending[];
    history: Revision[];
    gaps: Gap[];
    /** what happened or holds, as a situation and who plays each part in it (frames.ts): a sentence's own words aside */
    rels?: Rel[];
    /** what a relation is like, as you taught it: both ways, an inverse, passing on along a chain (relprops.ts) */
    props?: Prop[];
}
export interface Prop extends Told, RelProp {
}
/** A relation: the situation (a FrameNet frame), each role's words, said as no or as past, and the sentence it was read
 *  from. "Omar sold his guitar to Priya" is { Commerce_goods-transfer, Seller: Omar, Goods: his guitar, Buyer: Priya }:
 *  "who bought the guitar" asks its Buyer, whatever verb either used. */
export interface Rel extends Told {
    root: string;
    roles: Record<string, string>;
    neg: boolean;
    past: boolean;
}
export declare function book(): Book;
/** One way of saying each relation, for a sentence taught (a clause, no question mark) */
export declare function oneWay(t: string): string;
/** The same for a question: "Is X Ved by Y?" is "Does Y V X?", "Who is X Ved by?" and "Who does X work for?" are "Who
 *  Vs X?", "Who is X's employer?" is "Who employs X?" */
export declare function oneWayAsked(t: string): string;
/** Reads what you taught, keeps it, and says back what was kept; null when nothing in it reads as a lesson. */
export declare function learn(text: string, now?: number, src?: string[]): Promise<string | null>;
/** Forgets what was taught about something ("forget that every Zeron requires a blue crystal", "forget what I taught
 *  you about Zerons"); the number of things forgotten, or null when the request names nothing taught. */
export declare function forget(text: string): Promise<number | null>;
/** Forgets every taught thing, and every situation read from one, whose sentence has all these words (lower case,
 *  no little words): forget-told.ts, for every store at once. How many went. */
/** Erases everything taught, with its history (purgeTold in forget-told.ts). */
export declare function purgeLessons(): void;
/** A question answered with what you taught and, for this question only, the sentences of the file lines that may
 *  answer it (`lines`, each with its file's name), read by the same grammar into the same reasoning: "Machine A is a
 *  Velon" in one file and "every Velon uses a crystal" in another answer "what does Machine A use?". Nothing of the
 *  files is kept. Null when the files' lines add nothing to what you taught. At most 16 sentences are read. */
export declare function answerWithLines(question: string, lines: {
    text: string;
    from: string;
}[]): Promise<(Answer & {
    from: string[];
}) | null>;
/** Forgets what was taught at or after a time (`since`, the start of the turn that kept it) and up to `until` (its
 *  end, for Undo of one reply): what one sentence made, found by when it was made rather than by its words, so nothing
 *  else that shares them goes. No copy is kept. */
export declare function forgetSince(since: number, until?: number): number;
/** What you taught (not a teacher), one line per time it was kept (a sentence, or the sentences of one message),
 *  said back as about you: for Memory (my-mind.ts) and "what did I tell you", so nothing taught is kept unseen. */
export declare function toldLessons(): {
    at: number;
    label: string;
}[];
/** Each thing taught, as what it says (its list and its parts, not when or in what words it was said), so the same
 *  thing read from another sentence can be found: forget-told.ts forgets by this. */
export declare function taughtShapes(): {
    shape: string;
    at: number;
}[];
/** Forgets what was taught whose shape is one of these, with what it replaced; how many went. */
export declare function forgetShapes(shapes: Set<string>): number;
export declare function forgetWords(want: string[]): Promise<number>;
export interface Answer {
    text: string;
    why: string;
}
/** Keeps what a statement says as situations with their roles (for a statement another store kept, such as a fact
 *  about someone named): nothing else of it is read or kept here. Returns how many were kept. */
export declare function keepRel(text: string, now?: number): Promise<number>;
/** A question asked of the situations kept, by their roles; null when none answers it. */
export declare function askRel(question: string): Promise<Answer | null>;
export declare function answer(question: string): Promise<Answer | null>;
/** Whether a message names something you taught (a thing, a kind, something like it): then what was taught is asked
 *  first, before small talk ("are krells afraid of thunder?") or files. */
/** Names you gave a thing ("the ottawa core is PE1-OTT", "our main office is HQ-2"): what you called it and the name,
 *  for reading the next question by the name (Topogram pilot MB-T08). A name is one word written with a capital, a
 *  digit or a dash; "the creek is cold" gives none. */
export declare function namesGiven(): {
    called: string;
    name: string;
}[];
export declare function mentions(text: string): boolean;
/** A turn about what was taught rather than teaching: "study Tambers" (with the host's teachers), "confirm that",
 *  "forget what Ada taught you", "how well do you know Tambers?", "why can't you tell me whether ...". */
export declare function about(text: string, teachers: Teacher[]): Promise<Answer | null>;
/** An answer to a question asked as so, said as the answer to it asked with a no: "Yes" is "No", "Probably" is
 *  "Probably not", "Possibly" "Possibly not"; an answer that says neither ("I don't know", two that disagree) stays. */
export declare function turned(text: string): string;
export interface Study {
    asked: string[];
    accepted: string[];
    waiting: string[];
    rejected: {
        said: string;
        why: string;
    }[];
    failed: string[];
    shared?: number;
}
/** Studies something with the host's teachers: asks each for what it lacks (an explanation, exceptions,
 *  counterexamples, the questions it couldn't answer), reads the replies as lessons, and keeps only what
 *    - enough teachers said (two; with one teacher, nothing is kept until you confirm it),
 *    - no teacher contradicts, and nothing you told contradicts (what you told always wins),
 *    - and passes an exam it sets itself, offline, with no teacher: everything you taught is asked again with the new
 *      thing taken in, and must answer the same, and the new thing must answer as taught.
 *  The rest waits ("not qualified") or is turned away, with why. Taken in, it carries the teachers' names. */
export declare function study(about: string, teachers: Teacher[], timeoutMs?: number): Promise<Study>;
/** "confirm that" / "reject what Ada said": what teachers said in the last study, waiting for you. Only those words:
 *  "keep it" or "drop it" may be about anything. */
export declare function settle(text: string): Promise<string | null>;
/** "forget what Ada taught you": Ada's word taken back. What only Ada said goes; what others agreed with goes back to
 *  waiting, since fewer teachers now say it; what you confirmed stays, as yours; what of Ada's waits is dropped. */
export declare function revoke(text: string): Promise<string | null>;
/** Says what a study did, plainly. */
export declare function studied(about: string, s: Study): string;
export {};
