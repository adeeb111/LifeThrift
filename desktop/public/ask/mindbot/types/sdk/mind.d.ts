import { MindBotV2, type Snapshot } from "../developmental/v2.js";
import { installAll, installPackage, installedPackages, rollbackPackage, uninstallPackage, validatePackage, packageDigest } from "../developmental/package.js";
import { Perception, unitsToObservations } from "./perception.js";
import { formatOf, readFormat, slideUnits, tableUnits } from "./formats.js";
import { abduce, analogy, bayes, causalStatus, classify, combineReports, compare, conditionKind, counterfactual, deduce, induce, intervalRelation, isCircular, partOf, tenseOf } from "../developmental/reasoning.js";
import { assess } from "../developmental/truth.js";
import { applyRule, checkRule, compileRules } from "../developmental/compiler.js";
import { Library, readProse } from "../developmental/paragraphs.js";
import { due, level, newCard, retention, review } from "../developmental/spaced.js";
import { mayStudy, priorities } from "../developmental/resources.js";
import { Cortex } from "../developmental/cortex.js";
import { sleep } from "../developmental/sleep.js";
import { direction, findIdioms, languageRuns, learnAffixes, segmentWord } from "../developmental/langtools.js";
import { Conversation } from "../developmental/conversation.js";
import { execute, plan, validateProcedure } from "../developmental/plan.js";
import { MentorDesk } from "../developmental/mentor.js";
import { Genesis } from "../developmental/genesis.js";
export declare const SDK_VERSION = "2.0.0";
export type Store = {
    load(): Promise<Snapshot | null>;
    save(snapshot: Snapshot): Promise<void>;
};
/** Each app keeps its own store; nothing is shared between apps.
 *  Opens a mind on the app's own store. A stop given while the store loads ends the wait at once (H8-122): the load
 *  itself can't be cancelled, so the mind it makes is dropped, never returned. */
declare function open(store: Store, options?: {
    signal?: AbortSignal;
}): Promise<MindBotV2>;
/** A store that keeps everything in memory, for tests and short sessions. */
declare function memoryStore(): Store;
export declare const MindBot: Readonly<{
    version: "2.0.0";
    open: typeof open;
    memoryStore: typeof memoryStore;
    packages: Readonly<{
        install: typeof installPackage;
        installAll: typeof installAll;
        rollback: typeof rollbackPackage;
        uninstall: typeof uninstallPackage;
        installed: typeof installedPackages;
        validate: typeof validatePackage;
        digest: typeof packageDigest;
    }>;
    perception: Readonly<{
        Perception: typeof Perception;
        readFormat: typeof readFormat;
        formatOf: typeof formatOf;
        tableUnits: typeof tableUnits;
        slideUnits: typeof slideUnits;
        toObservations: typeof unitsToObservations;
    }>;
    reasoning: Readonly<{
        deduce: typeof deduce;
        induce: typeof induce;
        abduce: typeof abduce;
        analogy: typeof analogy;
        counterfactual: typeof counterfactual;
        conditionKind: typeof conditionKind;
        partOf: typeof partOf;
        compare: typeof compare;
        classify: typeof classify;
        causalStatus: typeof causalStatus;
        isCircular: typeof isCircular;
        intervalRelation: typeof intervalRelation;
        tenseOf: typeof tenseOf;
        bayes: typeof bayes;
        combineReports: typeof combineReports;
    }>;
    units: Readonly<{
        convert: typeof Genesis.convertMeasure;
        combine: typeof Genesis.combine;
        dimensions: typeof Genesis.dimensions;
    }>;
    truth: Readonly<{
        assess: typeof assess;
    }>;
    compiler: Readonly<{
        compile: typeof compileRules;
        apply: typeof applyRule;
        check: typeof checkRule;
    }>;
    scholar: Readonly<{
        Library: typeof Library;
        read: typeof readProse;
    }>;
    academy: Readonly<{
        newCard: typeof newCard;
        review: typeof review;
        due: typeof due;
        retention: typeof retention;
        level: typeof level;
    }>;
    study: Readonly<{
        Cortex: typeof Cortex;
        mayStudy: typeof mayStudy;
        priorities: typeof priorities;
        defaultPolicy: import("../developmental/resources.js").ResourcePolicy;
        sleep: typeof sleep;
    }>;
    language: Readonly<{
        direction: typeof direction;
        runs: typeof languageRuns;
        learnAffixes: typeof learnAffixes;
        segmentWord: typeof segmentWord;
        findIdioms: typeof findIdioms;
    }>;
    conversation: Readonly<{
        Conversation: typeof Conversation;
    }>;
    procedures: Readonly<{
        plan: typeof plan;
        execute: typeof execute;
        validate: typeof validateProcedure;
    }>;
    mentor: Readonly<{
        MentorDesk: typeof MentorDesk;
    }>;
}>;
export type { MindBotV2, Snapshot };
export type { EducationPackage, SignedPackage, InstallOptions } from "../developmental/package.js";
export type { Unit, Grant, Budget, SourceInput, OcrAdapter } from "./perception.js";
export type { FormatInput, StructuredUnit } from "./formats.js";
export type { Procedure, Step, Hooks } from "../developmental/plan.js";
export type { Teacher, DeskPolicy, Verdict } from "../developmental/mentor.js";
export type { Lexicon, Turn } from "../developmental/conversation.js";
