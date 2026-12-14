import { type Script } from "./script.js";
export type Op = "not" | "possible" | "ask";
export declare const OPS: readonly Op[];
/** A meaning over language-independent concept identities. Roles name what each concept does in the proposition. */
export type LangMeaning = {
    predicate: string;
    roles: Record<string, string>;
    polarity: "positive" | "negative";
    modality: "asserted" | "possible";
    act: "state" | "ask";
    /** Present when it is not the present tense. Facts in V2 are tenseless; tense is kept for reading and saying. */
    tense?: "past" | "future";
};
export type LangRef = {
    source: string;
    revision: string;
    span: string;
};
export type Origin = "document" | "conversation" | "correction" | "mentor" | "curriculum";
export type LanguageObservation = {
    id: string;
    kind: "utterance";
    ref: LangRef;
    origin: Origin;
    lang?: string;
    text?: string;
    meaning?: LangMeaning;
} | {
    id: string;
    kind: "aligned";
    ref: LangRef;
    origin: Origin;
    lang: string;
    text?: string;
    pair: {
        lang: string;
        text: string;
    };
} | {
    id: string;
    kind: "gloss";
    ref: LangRef;
    origin: Origin;
    lang: string;
    form: string;
    concept: string;
    negative: boolean;
};
export type Dep = {
    source: string;
    revision: string;
};
export type Position = "before-pred" | "after-pred" | "initial" | "final" | "free";
export type Consolidated = {
    kind: "lexeme";
    lang: string;
    form: string;
    concept: string;
    deps: Dep[];
    box: number;
    due: number;
    failures: number;
    /** Wall-clock time (ms) before which the word is not reviewed again, so spacing is in time as well as in
     *  activity: a word in box b waits 2^b hours (T10-34). Absent: due by activity alone. */
    dueAt?: number;
} | {
    kind: "construction";
    lang: string;
    parts: string[];
    deps: Dep[];
} | {
    kind: "operator";
    lang: string;
    form: string;
    op: Op;
    position: Position;
    deps: Dep[];
};
/** ("limit": statements read but not kept, past the derivation limit) */
export type GapKind = "unknown-word" | "unknown-language" | "unknown-construction" | "ambiguous" | "conflict" | "reinterpretation" | "limit";
export type LanguageGap = {
    id: string;
    kind: GapKind;
    lang?: string;
    form?: string;
    script?: string;
    detail?: string;
    refs: LangRef[];
    count: number;
    status: "open" | "asked" | "resolved";
};
export declare const STAGES: readonly ["script", "identification", "vocabulary", "constructions", "operators", "comprehension", "translation", "fluency"];
export type Stage = typeof STAGES[number];
export type Curriculum = {
    lang: string;
    materials: {
        source: string;
        revision: string;
        bytes: number;
        studied: boolean;
    }[];
    stages: {
        name: Stage;
        met: boolean;
        value: number;
        n: number;
    }[];
};
export type Practice = {
    lang: string;
    item: string;
    ok: boolean;
    tick: number;
    source?: string;
};
export type Derivation = {
    source: string;
    revision: string;
    fact?: string;
    atom: {
        relation: string;
        args: string[];
    };
    negative: boolean;
    modality: "asserted" | "possible";
    lexemes: string[];
    construction: string;
    /** Kept when the sentence was not in the present tense. Only present-tense statements become current facts. */
    tense?: "past" | "future";
};
export type LanguageState = {
    version: 1;
    clock: number;
    observations: LanguageObservation[];
    consolidated: Consolidated[];
    gaps: LanguageGap[];
    curricula: Curriculum[];
    practice: Practice[];
    derivations: Derivation[];
};
export declare const LIMITS: Readonly<{
    observations: 6000;
    consolidated: 20000;
    gaps: 512;
    curricula: 64;
    practice: 2000;
    derivations: 8192;
    text: 1024;
    roles: 4;
    tokens: 48;
    languages: 64;
}>;
/** Work limits for the learner, so it stays light on a small machine (4 GB RAM, two cores). The model is rebuilt
 *  from evidence after each change; these bound that rebuild. Hosts may lower or raise them within the caps. */
export type LanguageBudget = {
    modelItems: number;
    emIterations: number;
};
export declare const LANGUAGE_BUDGET_DEFAULTS: LanguageBudget;
/** Merge and check a budget. Instances keep their own (MindBotV2.configureLanguage); this does not change any. */
export declare function mergeLanguageBudget(base: LanguageBudget, next: Partial<LanguageBudget>): LanguageBudget;
/** The process default, used by instances that set no budget of their own. */
export declare function configureLanguage(next: Partial<LanguageBudget>): void;
export declare const languageBudget: () => LanguageBudget;
export declare const emptyLanguageState: () => LanguageState;
export declare const langCode: (v: unknown) => v is string;
export declare function validMeaning(m: unknown): m is LangMeaning;
export declare function validObservation(o: unknown): o is LanguageObservation;
export declare function validateLanguageState(s: unknown): asserts s is LanguageState;
type Kind = "predicate" | "entity";
export type Sense = {
    concept: string;
    score: number;
    support: number;
    status: "candidate" | "qualified" | "taught" | "consolidated";
    via: "alignment" | "gloss" | "consolidated" | "mentor";
};
type Template = {
    lang: string;
    parts: string[];
    support: number;
    roles: string[];
    key: string;
    ops: Op[];
};
type Item = {
    lang: string;
    keys: string[];
    meaning: LangMeaning;
    weight: number;
    ref: LangRef;
    derived: boolean;
    id: string;
};
type Affix = {
    form: string;
    stems: number;
    op?: Op;
};
export declare class LanguageModel {
    readonly langs: Set<string>;
    readonly scripts: Map<string, Map<Script, number>>;
    readonly spacing: Map<string, boolean>;
    readonly profiles: Map<string, {
        grams: Map<string, number>;
        total: number;
    }>;
    readonly lexicon: Map<string, Map<string, {
        count: number;
        sources: Set<string>;
    }>>;
    readonly senses: Map<string, Map<string, Sense[]>>;
    readonly contexts: Map<string, Map<string, number>>;
    readonly functionWords: Map<string, Set<string>>;
    readonly operators: Map<string, Map<string, Op>>;
    readonly positions: Map<string, Map<Op, {
        words: string[];
        position: Position;
    }>>;
    /** the items that showed each construction (by template key) and each operator marker (lang, op, phrase, place):
     *  what consolidating them rests on */
    readonly shownBy: Map<string, Item[]>;
    readonly slotForms: Map<string, Map<string, number>>;
    readonly surfaces: Map<string, Template[]>;
    readonly kinds: Map<string, Set<Kind>>;
    readonly templates: Map<string, Template[]>;
    readonly suffixes: Map<string, Affix[]>;
    readonly prefixes: Map<string, Affix[]>;
    readonly conflicts: {
        lang: string;
        form: string;
        taught: string;
        aligned: string;
    }[];
    /** Surface spelling of a word as written (names keep their capitals), and whether it is written as a name. */
    readonly display: Map<string, Map<string, {
        surface: string;
        capitalized: number;
        seen: number;
        lower: number;
    }>>;
    /** Nouns seen without an article in the singular (mass nouns such as rice), learned per language. */
    readonly bare: Map<string, Map<string, {
        bare: number;
        article: number;
    }>>;
    /** Grammar facts learned about content words by reading labelled sentences with a grammar pack. */
    readonly predClass: Map<string, Map<string, "adjective" | "noun" | "verb">>;
    readonly frames: Map<string, Map<string, {
        subject?: string;
        object?: string;
    }>>;
    /** In a script without capitals, how often a word was marked as a name (right before an engine 2 pack's
     *  name-object or ergative marker) or used as a bare object, per language. */
    readonly nameUse: Map<string, Map<string, {
        name: number;
        noun: number;
    }>>;
    /** Genders of nouns and names learned from verb agreement under an engine 2 pack, per language. */
    readonly genderUse: Map<string, Map<string, Map<"f" | "m" | "n", number>>>;
    readonly items: Item[];
    readonly derivedLabels: number;
    private readonly budget;
    private readonly evidence;
    private checker?;
    constructor(state: LanguageState, options?: {
        exclude?: ReadonlySet<string>;
        consolidated?: boolean;
        budget?: LanguageBudget;
    });
    private observeText;
    /** Word meanings by cross-situational alignment (IBM Model 1 over concepts, with an empty word for markers that
     *  have no word), then constructions, operator positions and affixes. */
    private learn;
    /** With a grammar pack, read the labelled sentences to learn each predicate's word class (verb, adjective or
     *  noun) and which role its subject and object take. */
    private learnGrammarUse;
    /** Concepts a word can mean in one language, through its inflected forms under the language's grammar pack. */
    lookup(lang: string, key: string): string[];
    private learnAffixes;
    private shown;
    private learnConstructions;
    /** "" for a bare form whose affixed form is known, "-x" / "x-" for a known stem plus an affix, "?" otherwise. */
    formLabel(lang: string, key: string): string;
    /** What a word can be in the given languages: a concept, an operator, a function word, or a word related to a
     *  known one by a learned affix (stem plus affix, or the bare form of a known affixed word). */
    analyse(key: string, langs: string[], prefer?: string): {
        lang: string;
        concept?: string;
        op?: Op;
        fn?: boolean;
        via: "lexicon" | "morphology";
        status?: Sense["status"];
    }[];
    identify(value: string): {
        state: "identified" | "uncertain" | "unknown";
        lang?: string;
        confidence: number;
        script?: Script;
        candidates: {
            lang: string;
            score: number;
        }[];
    };
    /** Read one sentence into a meaning, or say why not. Constructions decide roles; words may come from any acquired
     *  language (mixed-language sentences); markers of negation, uncertainty and questions are applied wherever they
     *  are. Unknown words are reported, never guessed. */
    parse(value: string, options?: {
        lang?: string;
        record?: boolean;
    }): ParseResult;
    /** Read a sentence with the language's grammar pack. Returns undefined when the pack's clause shapes do not fit,
     *  so the learned constructions get their turn. */
    private packParse;
    /** Say a meaning with the language's grammar pack from learned words, then read it back. */
    private packRealize;
    /** Say a meaning in an acquired language, then read it back: the wording is used only if it means the same.
     *  Word order and markers come from constructions seen with the same markers when there is one; otherwise the
     *  learned marker phrase is placed where it was seen. Word forms follow what each slot took in such sentences. */
    realize(meaning: LangMeaning, lang: string): RealizeResult;
    private compose;
}
export type ParseResult = {
    state: "empty";
} | {
    state: "parsed";
    meaning: LangMeaning;
    lang: string;
    construction: string;
    lexemes: string[];
    tokens: TokenView[];
    identified: ReturnType<LanguageModel["identify"]>;
    /** readings from constructions seen far less often (a dialect, a second sense): kept beside the reading, not dropped */
    minority?: LangMeaning[];
} | {
    state: "ambiguous";
    options: LangMeaning[];
    tokens: TokenView[];
    identified: ReturnType<LanguageModel["identify"]>;
} | {
    state: "ambiguous-word";
    form: string;
    tokens: TokenView[];
    identified: ReturnType<LanguageModel["identify"]>;
} | {
    state: "unknown-words";
    unknown: string[];
    partial?: LangMeaning;
    tokens: TokenView[];
    identified: ReturnType<LanguageModel["identify"]>;
} | {
    state: "no-construction";
    unknown: string[];
    tokens: TokenView[];
    identified: ReturnType<LanguageModel["identify"]>;
};
type TokenView = {
    text: string;
    script: Script;
    lang?: string;
    via?: string;
};
export type RealizeResult = {
    state: "realized";
    text: string;
    construction: string;
    seenWithTheseMarkers: boolean;
} | {
    state: "invalid" | "no-construction";
} | {
    state: "failed-check";
    problems?: string[];
} | {
    state: "missing-words";
    concepts: string[];
} | {
    state: "no-operator";
    op: Op;
};
/** The closed-class words of a language's grammar pack, or none when it has no pack. */
export declare function closedClass(lang: string): Set<string>;
export declare function graphemes(value: string): string[];
/** The model for a state. The model reads only the observations and consolidated lists, and every change either
 *  replaces a list or adds to it, so a cached model is reused only while both lists are the same and as long. */
export declare function modelOf(state: LanguageState, use?: LanguageBudget): LanguageModel;
/** Remove a source and everything that depended on it, including consolidated words and constructions. */
export declare function forgetLanguageSource(s: LanguageState, source: string): void;
/** Detach a source's raw text: its sentences (labelled or not) are dropped. What stays: what was consolidated from it,
 *  the words it taught one by one (glosses), the facts read from it (derivations, kept by interpretAll only while every
 *  word they were read with is still known), and its gaps and practice as history. To remove all of it, forget the
 *  source (forgetLanguageSource). */
export declare function closeLanguageBook(s: LanguageState, source: string): void;
export declare function recordGap(s: LanguageState, gap: Omit<LanguageGap, "id" | "count" | "status">): LanguageGap | undefined;
export declare function hashString(value: string): string;
export type Measure = {
    n: number;
    correct: number;
    wrong: number;
    abstained: number;
};
export type Competence = {
    lang: string;
    script: {
        scripts: string[];
        recognized: boolean;
    };
    ocr: {
        available: boolean;
        models: string[];
    };
    identification: Measure;
    vocabulary: {
        taught: number;
        qualified: number;
        candidate: number;
        consolidated: number;
        seenForms: number;
        coverage: number;
    };
    comprehension: Measure;
    translation: Measure;
    fluency: Measure & {
        meaningPreservedOtherWording: number;
    };
    constructions: number;
    operators: Op[];
    affixes: string[];
    level: "none" | "recognition" | "vocabulary" | "comprehension" | "communication";
};
/** What is held out with `held`: every copy of a held sentence under another id, every aligned pair holding it, and
 *  every utterance with the same meaning in any language (its translation), so nothing held out is learned (H8-37). */
export declare function heldOutWith(state: LanguageState, held: readonly {
    id: string;
    text?: string;
    meaning?: LangMeaning;
}[]): Set<string>;
/** Measured by four-fold cross-validation over labelled utterances, rebuilding the model without each fold.
 *  Consolidated knowledge is left out so nothing from the held-out fold leaks in. */
export declare function assessCompetence(state: LanguageState, lang: string, ocrModels?: string[], options?: {
    folds?: number;
    maxItems?: number;
    budget?: LanguageBudget;
}): Competence;
/** The proposition an asserted statement makes, over concept identities. Arguments are ordered by the role's place in
 *  the grammar (subject, object, then others by name), so "agent" and "subject", "theme" and "patient" make the same
 *  atom whichever name a source used. */
export declare function atomOf(meaning: LangMeaning): {
    relation: string;
    args: string[];
} | undefined;
/** Re-read every unlabelled utterance with the current model. Statements that parse become derivations; what does
 *  not parse becomes a learning gap (unknown word, unknown language, unknown construction, ambiguity). Derivations of
 *  sources whose raw text was closed are kept while the words they were read with are still known. */
export declare function interpretAll(s: LanguageState, use?: LanguageBudget): void;
/** Keep what is qualified, with its sources, so it survives a closed book. Returns how many entries were added.
 *  A caller may pass the model of an identical saved state to skip a rebuild. */
export declare function consolidate(s: LanguageState, now?: number, model?: LanguageModel): number;
export {};
