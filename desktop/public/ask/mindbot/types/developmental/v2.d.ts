import { type AssessOptions } from "./truth.js";
import { Growth } from "./growth.js";
import { assessCalibration } from "./calibration.js";
import { type ClauseExample, type Clause } from "./clauses.js";
import { type CurriculumItem, type CurriculumRecord } from "./cortex.js";
import { type Meaning, type Atom } from "./mir.js";
import { type TaxonomyProof } from "./taxonomy.js";
import { type LangMeaning, type LanguageBudget, type LanguageObservation, type LanguageState } from "./language.js";
export type { Atom } from "./mir.js";
export type Rule = {
    premise: Atom;
    conclusion: Atom;
    when?: {
        slot: number;
        equals: string;
    };
};
export type Lesson = {
    id: string;
    positive: boolean;
    before: Atom;
    after: Atom;
};
export type Provenance = {
    extractionConfidence?: number;
    authority?: string;
    origin: string;
    observedAt: number;
    extraction: "manual" | "adapter";
    scope: string;
};
export type Fact = {
    provenance?: Provenance;
    id: string;
    source: string;
    revision: string;
    atom: Atom;
    negative: boolean;
    span?: string;
};
export type SourceRevision = {
    source: string;
    revision: string;
    digest: string;
};
export type EvidenceRef = {
    source: string;
    revision: string;
    id: string;
};
export type CandidateProof = {
    premise: Atom;
    conclusion: Atom;
    rule: Rule;
    evidence: EvidenceRef;
};
type Review = {
    lessonId: string;
    attempts: number;
    streak: number;
    due: number;
};
type SemanticRecord = EvidenceRef & {
    meaning: Meaning;
    span?: string;
};
type Preference = {
    scope: string;
    name: string;
    value: string;
};
type ArchivedRevision = {
    clauses?: ClauseRecord[];
    revision: SourceRevision;
    facts: Fact[];
    meanings: SemanticRecord[];
};
type ClauseRecord = EvidenceRef & {
    clause: Clause;
};
type StudyGap = {
    question: Atom;
    count: number;
};
export type Snapshot = {
    forgotten?: string[];
    studyGaps?: StudyGap[];
    clauses?: ClauseRecord[];
    archive?: ArchivedRevision[];
    preferences?: Preference[];
    curriculum?: CurriculumRecord[];
    meanings?: SemanticRecord[];
    reviews?: Review[];
    version: 1;
    facts: Fact[];
    lessons: Lesson[];
    revisions?: SourceRevision[];
    dependencies?: Record<string, EvidenceRef[]>;
    language?: LanguageState;
};
export interface LocalStore {
    load(): Promise<Snapshot | null>;
    save(next: Snapshot): Promise<void>;
}
export { Genesis } from "./genesis.js";
export declare class Compiler {
    propose(examples: Lesson[]): Rule[];
    apply(r: Rule, a: Atom): Atom | null;
}
export declare class MindBotV2 {
    private state;
    private busy;
    private gaps;
    private epoch;
    private mentor?;
    private teaching?;
    readonly compiler: Compiler;
    private store;
    constructor(store: LocalStore);
    /** Keeps facts in the MindBot's one fact table (src/fact-table.ts) from now on: `wrap` gets the store this engine
     *  was made with and gives the store to use instead (developmental/fact-store.ts). Once per engine; the facts it
     *  holds now go with the next save. Whether the store was wrapped by this call. */
    useFacts(wrap: (inner: LocalStore) => LocalStore): boolean;
    private factsWrapped;
    private ledger?;
    /** Reads (and writes) tombstones through the MindBot's ledger of sources (lifecycle.ts). */
    useLedger(view: {
        has(source: string): boolean;
        add(source: string): void;
    } | undefined): void;
    open(): Promise<void>;
    private validate;
    private change;
    /** Sources named package.* are written only by the package installer (package.ts), so installed state cannot be
        forged by a fact (H8-125). */
    private installer;
    installing<T>(fn: () => Promise<T>): Promise<T>;
    private reserved;
    study(facts: Fact[]): Promise<void>;
    private removeSource;
    replaceSource(revision: SourceRevision, facts: Fact[], meanings?: SemanticRecord[], curriculumItem?: string, clauses?: ClauseRecord[]): Promise<void>;
    restoreRevision(source: string, archived: string, newRevision: string): Promise<void>;
    clear(): Promise<void>;
    forget(source: string): Promise<void>;
    /** Takes out everything learned from a source without a tombstone: for a document that changed, before its new
     *  version is learned (lifecycle.ts). */
    retract(source: string): Promise<void>;
    /** Every source anything is known from now (facts, meanings, clauses, language evidence). */
    sources(): string[];
    private purge;
    /** A copy of everything learned, with a checksum, for backup or moving to another device. The checksum finds
     *  damage, not tampering: it is not a signature, so a backup is trusted as much as wherever it was kept. */
    exportMemory(): {
        format: "mindbot-memory";
        version: 1;
        checksum: string;
        snapshot: Snapshot;
    };
    /** Restore a backup made by exportMemory. It replaces what is in memory. Sources forgotten here, or in the backup,
     *  stay forgotten: their facts, meanings and language evidence are dropped from what is restored. */
    importMemory(bundle: {
        format: string;
        version: number;
        checksum: string;
        snapshot: Snapshot;
    }): Promise<{
        dropped: string[];
    }>;
    /** Bounded forgetting: when there are more facts than maxFacts, forget whole sources, oldest first, never one in
     *  keep. Forgetting whole sources keeps every dependent conclusion consistent. Returns the sources forgotten. */
    retain(policy: {
        maxFacts: number;
        keep?: readonly string[];
    }): Promise<string[]>;
    /** How strongly the reported evidence supports an atom, with independent origins counted once and old evidence
     *  counting less; abstains (uncertain) when the evidence does not settle it. */
    assess(a: Atom, options?: AssessOptions): import("./truth.js").Assessment;
    practice(l: Lesson, dependencies?: EvidenceRef[]): Promise<void>;
    preference(scope: string, name: string): string | undefined;
    setPreference(scope: string, name: string, value: string | null): Promise<void>;
    enqueueStudy(item: CurriculumItem): Promise<void>;
    registerCurriculum(items: CurriculumItem[]): Promise<void>;
    rehearse(): Promise<{
        exercise: string;
        outcome: string;
    } | null>;
    recordFailedStudy(id: string): Promise<void>;
    nextStudy(topic: string | null, maxBytes: number): CurriculumItem | undefined;
    nextExercise(now?: number): {
        lessonId: string;
        premise: Atom;
        proposed: Atom;
    } | null;
    gradeExercise(lessonId: string, accepts: boolean): Promise<{
        correct: boolean;
    }>;
    candidates(): Rule[];
    private report;
    resolveConstruction(text: string, scope: string): Atom | undefined;
    phraseQuestion(meaning: Atom, scope: string): {
        text: string;
        evidence: EvidenceRef[];
    } | null;
    explainMeaning(meaning: Meaning): {
        text: string | null;
        candidate: {
            kind: "candidate";
            witnesses: EvidenceRef[];
            assumed?: import("./mir.js").Proposition[] | undefined;
        } | null;
        state: string;
        support: (EvidenceRef & {
            span?: string;
        })[];
        opposition: (EvidenceRef & {
            span?: string;
        })[];
    };
    inspectMeaning(question: Meaning): {
        state: string;
        support: (EvidenceRef & {
            span?: string;
        })[];
        opposition: (EvidenceRef & {
            span?: string;
        })[];
    };
    readMeanings(source: string): SemanticRecord[];
    assessSource(scope: string, authority: string, since: number, cases: Parameters<typeof assessCalibration>[0]): {
        total: number;
        duplicates: number;
        abstained: number;
        noConfidence: number;
        coverage: number;
        brier: number | null;
        brierAll: number;
        ece: number | null;
        reliability: {
            lower: number;
            count: number;
            accuracy: number;
            meanConfidence: number;
            sparse: boolean;
        }[];
    };
    inspectOrigins(a: Atom, scope?: string): {
        origin: string;
        positive: EvidenceRef[];
        negative: EvidenceRef[];
    }[];
    explainTaxonomy(a: Atom): TaxonomyProof | undefined;
    verifyTaxonomy(proof: TaxonomyProof): boolean;
    inspectReport(a: Atom): {
        state: string;
        proof: string[];
        evidence: {
            id: string;
            source: string;
            revision: string;
            negative: boolean;
            span?: string | undefined;
        }[];
    };
    query(a: Atom): {
        state: string;
        proof: string[];
        evidence: {
            id: string;
            source: string;
            revision: string;
            negative: boolean;
            span?: string | undefined;
        }[];
    };
    verifyReport(a: Atom, reference: EvidenceRef, negative: boolean): boolean;
    preview(a: Atom): Atom[];
    explainCandidates(premise: Atom): CandidateProof[];
    learnClause(evidence: EvidenceRef, examples: ClauseExample[]): Promise<Clause | null>;
    teachClause(evidence: EvidenceRef, clause: Clause): Promise<void>;
    experience(scope: string): Growth;
    resolveLabel(scope: string, label: string): {
        state: string;
        groups: {
            entities: string[];
            evidence: EvidenceRef[];
        }[];
        excluded: string[];
    };
    describeConcept(category: string, scope: string): {
        property: string;
        inside: number;
        outside: number;
        unknown: number;
        witnesses: EvidenceRef[];
    }[];
    evidenceDetails(references: EvidenceRef[]): {
        id: string;
        source: string;
        revision: string;
        span: string | undefined;
        negative: boolean;
    }[];
    classifyByExample(scope: string, entity: string, category: string): {
        property: string;
        inside: number;
        outside: number;
        evidence: {
            id: string;
            source: string;
            revision: string;
            span: string | undefined;
            negative: boolean;
        }[];
    } | null;
    private clauseFor;
    queryProperty(scope: string, entity: string, property: string): {
        state: string;
        evidence: {
            id: string;
            source: string;
            revision: string;
            span: string | undefined;
            negative: boolean;
        }[];
    };
    clauseArtifact(reference: EvidenceRef): {
        version: number;
        domain: string;
        reference: EvidenceRef;
        clause: Clause;
        sourceAtom: Atom;
    } | null;
    explainClause(goal: Atom, reference: EvidenceRef, domain?: string): {
        conclusion: Atom;
        rule: EvidenceRef;
        witnesses: EvidenceRef[];
    } | null;
    explainTransfer(start: Atom, goal: Atom): {
        premise: Atom;
        conclusion: Atom;
        evidence: {
            id: string;
            revision: string;
            source: string;
        };
        steps: Rule[];
    } | null;
    composeProcedure(scope: string, initial: Atom[], goal: Atom): {
        entity: string;
        scope: string;
        premise: EvidenceRef;
        steps: {
            before: string;
            after: string;
            action: string;
            evidence: EvidenceRef[];
        }[];
    } | null;
    planProcedure(goals: Atom[], available: Atom[]): ({
        goal: Atom;
        evidence: {
            id: string;
            source: string;
            revision: string;
            negative: boolean;
            span?: string | undefined;
        }[];
        transfer: null;
    } | {
        goal: Atom;
        evidence: never[];
        transfer: {
            premise: Atom;
            conclusion: Atom;
            evidence: {
                id: string;
                revision: string;
                source: string;
            };
            steps: Rule[];
        };
    })[] | null;
    verifyTransfer(proof: {
        premise: Atom;
        conclusion: Atom;
        evidence: EvidenceRef;
        steps: Rule[];
    }): boolean;
    verifyCandidate(proof: CandidateProof): boolean;
    private syncLanguageFacts;
    /** What language sources said was true in the past or will be true in the future. These are kept with their tense
     *  and never answer a question about now (query); this is where a question about then is answered. */
    queryHistory(a: Atom): {
        tense: "future" | "past";
        negative: boolean;
        source: string;
        revision: string;
        id: string;
    }[];
    private language;
    learnLanguage(observations: LanguageObservation[]): Promise<void>;
    /** A correction: the word means this concept (and, if given, not the one it was read as). */
    correctWord(lang: string, form: string, concept: string, ref: {
        source: string;
        revision: string;
        span: string;
    }, wrong?: string): Promise<void>;
    /** Keep what is qualified, with its sources, then let go of the source's raw text. */
    closeLanguageSource(source: string): Promise<void>;
    consolidateLanguage(): Promise<number>;
    /** For the Language Academy: bounded edits to curricula, practice and review state, validated like any change. */
    changeLanguage(fn: (l: LanguageState) => void, options?: {
        reread?: boolean;
    }): Promise<void>;
    /** This instance's language work budget. Each instance keeps its own, so one product's setting never changes another's. */
    private langBudget?;
    languageBudget(): LanguageBudget;
    configureLanguage(next: Partial<LanguageBudget>): void;
    /** The language model of the saved state, built once and reused until the state changes. */
    languageModel(): import("./language.js").LanguageModel;
    languageSnapshot(): LanguageState;
    read(text: string, lang?: string): import("./language.js").ParseResult;
    say(meaning: LangMeaning, lang: string): import("./language.js").RealizeResult;
    /** Answer a question asked in any acquired language from evidence learned in any language. */
    ask(text: string, replyIn?: string): {
        state: "not-understood";
        read: {
            state: "empty";
        } | {
            state: "ambiguous";
            options: LangMeaning[];
            tokens: {
                text: string;
                script: import("./script.js").Script;
                lang?: string;
                via?: string;
            }[];
            identified: ReturnType<import("./language.js").LanguageModel["identify"]>;
        } | {
            state: "ambiguous-word";
            form: string;
            tokens: {
                text: string;
                script: import("./script.js").Script;
                lang?: string;
                via?: string;
            }[];
            identified: ReturnType<import("./language.js").LanguageModel["identify"]>;
        } | {
            state: "unknown-words";
            unknown: string[];
            partial?: LangMeaning;
            tokens: {
                text: string;
                script: import("./script.js").Script;
                lang?: string;
                via?: string;
            }[];
            identified: ReturnType<import("./language.js").LanguageModel["identify"]>;
        } | {
            state: "no-construction";
            unknown: string[];
            tokens: {
                text: string;
                script: import("./script.js").Script;
                lang?: string;
                via?: string;
            }[];
            identified: ReturnType<import("./language.js").LanguageModel["identify"]>;
        };
    } | {
        state: "not-understood";
        read: {
            state: "parsed";
            meaning: LangMeaning;
            lang: string;
            construction: string;
            lexemes: string[];
            tokens: {
                text: string;
                script: import("./script.js").Script;
                lang?: string;
                via?: string;
            }[];
            identified: ReturnType<import("./language.js").LanguageModel["identify"]>;
            minority?: LangMeaning[];
        };
    } | {
        state: string;
        read: {
            state: "parsed";
            meaning: LangMeaning;
            lang: string;
            construction: string;
            lexemes: string[];
            tokens: {
                text: string;
                script: import("./script.js").Script;
                lang?: string;
                via?: string;
            }[];
            identified: ReturnType<import("./language.js").LanguageModel["identify"]>;
            minority?: LangMeaning[];
        };
        report: {
            state: string;
            proof: string[];
            evidence: {
                id: string;
                source: string;
                revision: string;
                negative: boolean;
                span?: string | undefined;
            }[];
        };
        reply?: string | undefined;
        lang: string;
    };
    languageCompetence(lang: string, ocrModels?: string[]): import("./language.js").Competence;
    languageGaps(): import("./language.js").LanguageGap[];
    exportSnapshot(): Snapshot;
    /** The revisions ever written for a source, oldest first (a forgotten source keeps its history, so none is reused). */
    revisionsOf(source: string): string[];
    /** Whether anything is known from a source now: facts, meanings, clauses or language evidence. */
    holds(source: string): boolean;
    /** Whether a source was forgotten (and stays forgotten until studied again on purpose). */
    forgotten(source: string): boolean;
    private rankedGaps;
    nextGap(): string;
    consolidate(): Promise<{
        question: {
            relation: string;
            args: string[];
        };
        count: number;
    }[]>;
    setMentor(provider?: (a: Atom, signal: AbortSignal) => Promise<Lesson[]>): void;
    selectMentor(options: {
        providerId: string;
        location: "local" | "remote";
        localOnly: boolean;
        relations: string[];
        maxRequests: number;
        maxCost: number;
        costPerRequest: number;
    }, provider: (input: Atom, signal: AbortSignal) => Promise<Lesson[]>): () => {
        providerId: string;
        calls: number;
        reservedCost: number;
    };
    requestLesson(a: Atom, timeoutMs?: number): Promise<Lesson[]>;
}
