import { type Script } from "./script.js";
import type { Clause, ClauseShape } from "./grammar.js";
/** One inflection rule. It fits a base form that ends in `cut` (when given) and matches `when` (when given). The
 *  result is `pre` + the base without `cut` (or without its last `drop` characters) + `add`. `add` and `pre` may
 *  hold one space, for forms of two words (Hindi खाता है, नहीं खाता). `add` may also start with a space, for a word
 *  after the verb and nothing joined to it (Chinese 吃 了). */
export type Rule = {
    when?: string;
    cut?: string;
    drop?: number;
    add: string;
    pre?: string;
};
/** Agreement key to rules. Keys: person and number ("1sg", "3pl") with an optional gender (".m", ".f", ".n") for
 *  verbs; number and gender ("sg.f", "pl", "m") for nouns and adjectives; "other" for everything else. */
export type Table = Record<string, Rule[]>;
/** One word, or a word per agreement key. An empty string means no word (zero copula). */
export type Forms = string | Record<string, string>;
export type Gender = "m" | "f" | "n";
export type Tense = "present" | "past" | "future";
/** A role is the subject, the object, an adposition before or after the noun (with an optional noun case), a
 *  postposition joined to the noun (`join`, Bengali -কে), or a noun case alone (Russian dative Пете, Bengali
 *  locative ঘরে). */
export type Role2 = "subject" | "object" | {
    prep: string;
    case?: string;
} | {
    post: string;
    case?: string;
    join?: boolean;
} | {
    case: string;
};
export type Pronoun2 = {
    subject: string;
    object: string;
    person: 1 | 2 | 3;
    number: "sg" | "pl";
    /** Default masculine. */
    gender?: Gender;
    /** Number for adjectives when it differs from the verb's (Hindi तुम takes plural adjectives). */
    agreeNumber?: "sg" | "pl";
    /** The subject form in the ergative past (Hindi मैंने). */
    ergative?: string;
    /** The object form placed by `clitics` (Spanish me, Arabic ـني as a suffix). */
    clitic?: string;
    /** The form after an adposition (Spanish mí). */
    oblique?: string;
    /** Whole phrases for a role, used in place of adposition + pronoun (Spanish conmigo, Hindi मेरे साथ). */
    phrases?: Record<string, string>;
};
export type Modal2 = {
    verb?: string;
    word?: Forms;
    follows: "infinitive" | "stem" | "finite";
    place: "before" | "after";
};
export type ArticleUse = "bare" | "definite" | "partitive";
export type Pack2 = {
    engine: 2;
    code: string;
    name: string;
    /** The script the language is written in. A sentence is read with the pack only when its letters are in it. */
    script: Script;
    order: "SVO" | "SOV" | "VSO";
    /** False: words are joined with no space (Chinese). */
    spaces?: boolean;
    /** What ends a statement. Default ".". */
    stop?: string;
    /** Letters that count as vowels for elision. */
    vowels: string;
    roles: Record<string, Role2>;
    defaults: {
        subject: string;
        object: string;
    };
    /** Where obliques go. Default: after the verb, or before it in SOV. before-main (SVO): just before the main verb,
     *  after the negation and a modal before it (Chinese 我不会在家吃饭). */
    obliques?: "before-verb" | "after-verb" | "before-main";
    /** Gender of a noun by its ending. `names` (optional) is used for names before `rules`; `words` lists exceptions. */
    gender: {
        rules: {
            when: string;
            gender: Gender;
        }[];
        names?: {
            when: string;
            gender: Gender;
        }[];
        words?: Record<string, Gender>;
        default: Gender;
    };
    /** Verb tables by name: present, past, future, present.neg, past.neg, future.neg, infinitive, stem. A ".neg"
     *  table holds the negation itself. */
    verbs: Record<string, Table>;
    /** Irregular verbs: lemma → table name → agreement key → form. */
    irregular: Record<string, Record<string, Record<string, string>>>;
    /** Copula forms by tense, and by tense + ".neg". `lemma` is the copula verb that follows a modal. `byKind` gives
     *  other copula forms for adjective or noun predicates (Chinese 很, 是). */
    copula: {
        lemma?: string;
        forms: Record<string, Forms>;
        byKind?: {
            adjective?: Record<string, Forms>;
            noun?: Record<string, Forms>;
        };
        /** The noun case an adjective or noun complement takes when a copula word or a modal is said (Arabic accusative
         *  سعيدا after كان and ليس, Russian instrumental врачом after был). Names a table in `nouns.cases`. */
        marked?: {
            adjective?: string;
            noun?: string;
        };
    };
    /** Possible (can, may) and, when the pack has no future table, future. A modal is a verb inflected by the tables
     *  or a fixed word, followed by the main verb's infinitive, stem or finite form, before or after it. */
    modals: {
        possible: Modal2;
        future?: Modal2;
    };
    /** before-verb: before the whole verb group; before-finite and after-finite: next to the finite verb (and its
     *  clitics); after-verb: after the last verb word; around: `word` before and `after` after the finite verb. */
    negation: {
        word: string | {
            present?: string;
            past?: string;
            future?: string;
        };
        place: "before-verb" | "before-finite" | "after-finite" | "after-verb" | "around";
        after?: string;
        /** With around: `after` goes after the first word of a two-word finite form (French n'ai pas mangé). */
        wrapFirst?: boolean;
    };
    question: {
        strategy: "particle" | "intonation";
        particle?: string;
        place?: "start" | "end" | "after-subject";
        open?: string;
        mark: string;
    };
    /** Indefinite article for singular count nouns; `plural` says what a plural or mass noun takes in each position. */
    articles?: {
        indefinite?: Forms;
        definite?: Forms;
        partitive?: Forms;
        plural?: {
            subject?: ArticleUse;
            object?: ArticleUse;
            oblique?: ArticleUse;
        };
        predicate?: boolean;
        /** The word that takes the place of an object's indefinite or partitive article in a negative clause (French
         *  de: pas de pain). An article may hold one space (French de la). */
        negative?: string;
    };
    /** Two words written as one ("a el" → "al"). */
    contractions?: Record<string, string>;
    /** Elision is applied before contractions (French de l'eau, not du eau). */
    elideFirst?: boolean;
    /** A word shortened before a vowel and joined to the next word ("le" → "l'"). */
    elision?: Record<string, string>;
    nouns: {
        /** Plural rules by gender ("m", "f", "other"). */
        plural: Table;
        /** Case rules by case name, keyed by number and gender; a case form includes number. */
        cases?: Record<string, Table>;
        /** Irregular nouns: lemma → "plural" or case + "." + number ("obl.sg") → form. */
        irregular?: Record<string, Record<string, string>>;
        /** A learned word whose ending matches this is taken as plural when a plural rule could have made it. */
        pluralGuess?: string;
        /** True: names take case forms too (Russian Пете, Ивана; Bengali রামের, ঢাকায়). Keys "name.sg.m", "name.sg" are
         *  tried first for names. Default: a name keeps its form. */
        names?: boolean;
    };
    /** The case a noun object takes (Russian accusative). */
    objectCase?: string;
    /** A word said in another form before a vowel, still as its own word (Russian о → об). */
    beforeVowel?: Record<string, string>;
    /** "X is in Y": the copula for a place when it is not the usual one (Spanish and Portuguese estar), with its verb
     *  `lemma` after a modal, and the way the place is marked when it is not the location role's (French en). */
    place?: {
        lemma?: string;
        forms?: Record<string, Forms>;
        role?: Role2;
    };
    /** "the capital of France": how a noun takes an owner. `prep` before the owner (de), `post` after it (Chinese 的,
     *  Hindi का/की by the head's gender), `case` for the owner (Russian genitive Франции), `before`: the owner comes
     *  before the head (法国的首都). `bare`: the head takes no definite article (Arabic عاصمة فرنسا). None of prep, post
     *  and case: the owner just follows the head. */
    genitive?: {
        prep?: string;
        post?: Forms;
        case?: string;
        before?: boolean;
        bare?: boolean;
    };
    /** Fixed words that a verb table puts beside the verb (Arabic سوف): never read as the main verb. */
    particles?: string[];
    /** Adjective agreement for copular predicates, keyed by number and gender. */
    adjective?: Table;
    /** A marker for objects that are names (Spanish personal a, Hindi को, Bengali -কে). */
    nameObject?: {
        word: string;
        place: "before" | "after" | "suffix";
    };
    /** Ergative past (Hindi, Urdu): in the past with an object, the subject takes this word and the verb agrees with
     *  the object (third person singular masculine when the object is marked). */
    ergative?: {
        word: string;
        case?: string;
    };
    /** Object pronouns as clitics: before the finite verb, or as a suffix on it. `roles` may name "object". */
    clitics?: {
        place: "before-finite" | "suffix";
        roles: string[];
        /** before-main: after a modal, clitics go before the verb that follows it (French peut me voir). */
        withModal?: "before-main";
        /** With suffix clitics: a verb ending that changes before the clitic (Arabic شكروا + ني → شكروني: وا → و). */
        join?: Record<string, string>;
    };
    pronouns: Record<string, Pronoun2>;
};
export declare const isPack2: (p: unknown) => p is Pack2;
/** A pack's own entry for a key. Keys come from learned words and callers, so "constructor" or "__proto__" must not
 *  reach Object.prototype. */
export declare const own: <T>(table: Readonly<Record<string, T>> | undefined, key: string) => T | undefined;
/** A pack is data from outside: anything malformed, even a null where an object belongs, is refused, never thrown. */
export declare function validPack2(p: unknown): p is Pack2;
export type Agree = {
    person: 1 | 2 | 3;
    number: "sg" | "pl";
    gender: Gender;
    adjNumber: "sg" | "pl";
};
export declare const verbKeys: (a: Agree) => string[];
export declare function genderOf(pack: Pack2, value: string, name?: boolean): Gender;
export declare function verbForm(pack: Pack2, lemma: string, table: string, keys: readonly string[]): string | undefined;
export declare function pluralOf2(pack: Pack2, lemma: string, gender?: Gender): string;
export type Lemma2 = {
    lemma: string;
    form: string;
    agree?: string;
};
/** Forms that are verb forms (not base, plural, case or adjective forms). */
export declare const isVerbLabel: (form: string) => boolean;
export declare function lemmatize2(pack: Pack2, token: string): readonly Lemma2[];
/** The adposition of a role; a role marked by case alone is labelled "*" + its case ("*dat"), which no word can be. */
declare const adpOf: (r: Role2 | undefined) => string | undefined;
export declare const roleAdposition: typeof adpOf;
export type Features = {
    tense: Tense;
    polarity: "positive" | "negative";
    modality: "asserted" | "possible";
};
export declare function generate2(pack: Pack2, clause: Clause): {
    words: string[];
    sentence: string;
} | {
    error: string;
};
/** Every closed-class word of a pack, for the learner to leave out of word alignment. */
export declare function closedWords2(pack: Pack2): Set<string>;
/** The pronoun concept a word stands for under a pack, in any of its forms. */
export declare function pronounOf2(pack: Pack2, w: string): string | undefined;
/** Whether a text is written in the pack's script (its most common script). */
export declare function inScript(pack: Pack2, value: string): boolean;
export declare function readClause2(pack: Pack2, keys: string[], questionMark: boolean): ClauseShape | undefined;
export {};
