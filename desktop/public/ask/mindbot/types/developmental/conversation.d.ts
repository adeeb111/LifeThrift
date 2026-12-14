import type { Atom, MindBotV2 } from "./v2.js";
export type Phrase = {
    kind: "noun";
    phrase: string;
    relation: string;
} | {
    kind: "verb";
    phrase: string;
    third: string;
    relation: string;
};
export type Lexicon = {
    phrases: Phrase[];
    names: Record<string, string[]>;
};
export type Turn = {
    intent: "greeting";
    text: string;
} | {
    intent: "answer";
    text: string;
    atom: Atom;
    state: string;
} | {
    intent: "list";
    text: string;
    relation: string;
    items: string[];
} | {
    intent: "clarify";
    text: string;
    options: string[];
} | {
    intent: "statement";
    text: string;
    atom: Atom;
    negative: boolean;
} | {
    intent: "unknown";
    text: string;
    why: string;
};
export declare class Conversation {
    private last?;
    private pending?;
    private readonly mind;
    private readonly lexicon;
    constructor(mind: MindBotV2, lexicon: Lexicon);
    private name;
    /** Every name the engine has a fact about, read once per turn. */
    private mentioned?;
    private known;
    /** A name read as an id: from the lexicon (its own entries only, never `constructor`), or the phrase itself when
     *  the engine knows it. A name it has never seen is not made up into an entity, except in a statement (`invent`),
     *  which may introduce one. */
    private entity;
    private compose;
    /** The separate reader: reads a composed answer back into an atom and a state, without using compose(). */
    private readBack;
    private ask;
    /** Parts are names to read, or ids already chosen (a clarification resumes with ids, never their words). */
    private resolve;
    turn(input: string): Turn;
}
