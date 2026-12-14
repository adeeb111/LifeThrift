import { isPack2, type Pack2 } from "./grammar-engine.js";
/** One inflection rule: when the base form matches `when`, drop `drop` characters from its end and add `add`. */
export type Inflect = {
    when: string;
    drop: number;
    add: string;
};
export type GrammarPack = {
    code: string;
    name: string;
    order: "SVO" | "SOV" | "VSO";
    /** How each semantic role is said: as the subject, the object, or with a preposition. */
    roles: Record<string, "subject" | "object" | {
        prep: string;
    }>;
    /** Roles read back from the subject and object position when a predicate has no learned role frame. */
    defaults: {
        subject: string;
        object: string;
    };
    copula: {
        present: Record<string, string>;
        past: Record<string, string>;
    };
    support: {
        present: Record<string, string>;
        past: Record<string, string>;
    };
    modals: {
        possible: string;
        future: string;
    };
    negation: string;
    question: {
        strategy: "aux-inversion" | "particle";
        particle?: string;
        mark: string;
    };
    articles: {
        indefinite: string;
        beforeVowel?: string;
        definite: string;
    };
    /** Words for the speaker and the listener, by grammatical position. Concept ids are fixed: self, listener. */
    /** `written`: how the word is written inside a sentence when it is not as in `subject` (English I). */
    pronouns: Record<string, {
        subject: string;
        object: string;
        person: 1 | 2 | 3;
        number: "sg" | "pl";
        written?: string;
    }>;
    morphology: {
        thirdSingular: Inflect[];
        past: Inflect[];
        plural: Inflect[];
    };
    /** `participle`: the past participle when it is not the past (eaten), for "may have eaten". */
    irregular: {
        verbs: Record<string, {
            thirdSingular?: string;
            past?: string;
            participle?: string;
        }>;
        nouns: Record<string, string>;
    };
    vowels: string;
};
export declare const ENGLISH: GrammarPack;
/** Any pack: English's own shape, or a pack for the general engine. */
export type AnyPack = GrammarPack | Pack2;
export declare const PACKS: Readonly<Record<string, AnyPack>>;
export { isPack2 };
/** The pack for a language, when a text is written in the pack's script. English declares no script. */
export declare function packFor(lang: string, value: string): AnyPack | undefined;
export declare function validPack(p: unknown): p is AnyPack;
export type Agreement = {
    person: 1 | 2 | 3;
    number: "sg" | "pl";
};
/** A host may back a pack's word forms with a fuller offline library (for English, for example, compromise's
 *  conjugation, MIT licensed). The pack's own rules are the fallback, so nothing here requires the library. */
export type Morphology = {
    verb(lemma: string, form: "thirdSingular" | "past"): string | undefined;
    plural(lemma: string): string | undefined;
    lemmas(form: string): {
        lemma: string;
        form: "base" | "thirdSingular" | "past" | "plural";
    }[];
};
export declare function setMorphology(code: string, morphology?: Morphology): void;
export declare function inflectVerb(pack: GrammarPack, lemma: string, form: "base" | "thirdSingular" | "past" | "participle"): string;
export declare function pluralOf(pack: GrammarPack, lemma: string): string;
/** Every way a surface form could come from a base form under this pack, most specific first. English labels are
 *  base, thirdSingular, past and plural; engine 2 packs label a form by its table (present, past, future, stem,
 *  infinitive, a ".neg" table), plural, case.<name> or adjective, with the agreement key. */
export declare function lemmatize(pack: GrammarPack, form: string): {
    lemma: string;
    form: "base" | "thirdSingular" | "past" | "plural";
}[];
export declare function lemmatize(pack: AnyPack, form: string): readonly {
    lemma: string;
    form: string;
    agree?: string;
}[];
/** `word` is the word as known (a plural noun may already be plural). `lemma`, when given, is its singular base,
 *  which engine 2 packs inflect for number and case. */
export type NounPhrase = {
    word: string;
    kind: "name" | "noun" | "pronoun";
    number: "sg" | "pl";
    pronoun?: string;
    mass?: boolean;
    lemma?: string;
    /** "the cat" rather than "a cat" (engine 1; engine 2 packs choose articles by position). */
    definite?: boolean;
    /** A gender learned from agreement, used by engine 2 packs in place of their gender rules. */
    gender?: "m" | "f" | "n";
};
export type Clause = {
    /** kind "place": "X is in Y", the copula for a place (Spanish estar) with the `location` argument as its
     *  complement. A noun predicate may give its `gender` (una maestra), be `definite` (la capital) and have an owner
     *  `of` (the capital of France), said with the pack's genitive. */
    predicate: {
        lemma: string;
        kind: "verb" | "adjective" | "noun" | "place";
        gender?: "m" | "f" | "n";
        definite?: boolean;
        of?: NounPhrase;
    };
    args: Record<string, NounPhrase>;
    polarity: "positive" | "negative";
    modality: "asserted" | "possible";
    act: "state" | "ask";
    tense: "present" | "past" | "future";
};
/** Arrange and inflect a clause under a pack. Returns the words, or why it cannot. */
export declare function generate(pack: AnyPack, clause: Clause): {
    words: string[];
    sentence: string;
} | {
    error: string;
};
/** Read a clause shape under a pack. Content words are left as surface forms; the caller maps them to meanings. */
/** `mass` (engine 2) marks a noun read with a partitive article, or with the article a pack gives plural and mass
 *  nouns in that position. An oblique's `prep` is its adposition, before or after the noun. */
export type ClauseShape = {
    subject?: {
        word: string;
        article: boolean;
        pronoun?: string;
        mass?: boolean;
    };
    predicate?: {
        word: string;
        kind: "verb" | "adjective-or-noun";
        article: boolean;
    };
    object?: {
        word: string;
        article: boolean;
        pronoun?: string;
        mass?: boolean;
    };
    obliques: {
        prep: string;
        word: string;
        pronoun?: string;
        article?: boolean;
        mass?: boolean;
    }[];
    polarity: "positive" | "negative";
    modality: "asserted" | "possible";
    act: "state" | "ask";
    tense: "present" | "past" | "future";
    verbForm?: "base" | "thirdSingular" | "past";
    /** Engine 2: the genders the verb's form allows for the noun it agrees with (the subject, or the object in the
     *  ergative past). One gender is evidence of the noun's gender. */
    agreement?: {
        with: "subject" | "object";
        genders: ("m" | "f" | "n")[];
    };
    leftover: string[];
};
export declare function readClause(pack: AnyPack, keys: string[], questionMark: boolean): ClauseShape | undefined;
/** The closed-class words of a pack: grammar, not content. */
export declare function closedWords(p: AnyPack): Set<string>;
/** The pronoun concept a word is a form of, under a pack. */
export declare function pronounOf(p: AnyPack, w: string): string | undefined;
/** The adposition that marks a role, before or after the noun; none for subject and object. A role marked by case
 *  alone (engine 2) has the label "*" + its case. */
export declare function adpositionOf(spec: AnyPack["roles"][string] | undefined): string | undefined;
/** Two clauses said as one sentence: "Japón es un país y está en Asia", "Japan is in Asia, and its capital is
 *  Tokyo". `conj` is the joining word (y, and, but, 而, و). `drop`: the second clause leaves out its subject when it
 *  is the first clause's (Spanish, Hindi, Chinese, French with a shared verb phrase); `subject` puts other words in
 *  place of the second clause's subject ("it", "its capital"). `comma` writes a comma before the joining word. The
 *  words come from `generate`, so a clause the pack cannot say gives null, never a guess. In English the pronoun I
 *  is written with a capital (the engine itself keeps the lower case its fixture pins). */
export declare function joinClauses(pack: AnyPack, first: Clause, second: Clause, how: {
    conj: string;
    drop?: boolean;
    subject?: string;
    comma?: boolean;
}): string | null;
