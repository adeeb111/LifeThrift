import { type Atom, type Meaning } from "./mir.js";
import { type LanguageObservation } from "./language.js";
import type { MindBotV2 } from "./v2.js";
export declare const PACKAGE_FORMAT = "mindbot-education";
/** Licences a package may carry. Anything else is refused, so nothing with unclear terms gets in. */
export declare const LICENCES: readonly ["CC0-1.0", "CC-BY-4.0", "CC-BY-SA-4.0", "MIT", "Apache-2.0", "public-domain"];
export type Licence = typeof LICENCES[number];
/** `id` is an opaque key: kept when the fact is corrected, never made again from its words (education/ids.json).
 *  `note` is a short caveat said with the fact ("1000 in SI; Windows counts 1024"). */
export type PackageFact = {
    id: string;
    atom: Atom;
    negative?: boolean;
    note?: string;
};
export type PackageMeaning = {
    id: string;
    meaning: Meaning;
};
export type EducationPackage = {
    format: typeof PACKAGE_FORMAT;
    version: 1;
    id: string;
    release: string;
    title: string;
    domain: string;
    licence: Licence;
    provenance: {
        author: string;
        sources: string[];
    };
    dependencies: {
        id: string;
        range: string;
    }[];
    facts: PackageFact[];
    meanings?: PackageMeaning[];
    language?: Omit<LanguageObservation, "ref">[];
};
export type SignedPackage = {
    package: EducationPackage;
    signature?: {
        keyId: string;
        value: string;
    };
};
export type InstallOptions = {
    /** Public Ed25519 keys (64 hex characters) by key id. */
    trusted?: Record<string, string>;
    /** The SHA-256 the package must have, as listed in a manifest you trust. */
    pinnedDigest?: string;
    allowUnsigned?: boolean;
};
export type InstalledPackage = {
    id: string;
    release: string;
    revision: string;
    licence: string;
    dependencies: {
        id: string;
        range: string;
    }[];
};
/** Checks a package and throws with the first problem found. */
export declare function validatePackage(value: unknown): asserts value is EducationPackage;
/** JSON with keys in a fixed order, so the same package always has the same digest. Like JSON, it leaves out keys
 *  whose value is undefined, so a package has the same digest before and after a trip through JSON. */
export declare function canonical(value: unknown): string;
export declare function packageDigest(pkg: EducationPackage): Promise<string>;
export declare function verifyPackageSignature(signed: SignedPackage, trusted: Record<string, string>): Promise<boolean>;
/** Exact "1.2.3", caret "^1.2.3" (same major), tilde "~1.2.3" (same minor) or ">=1.2.3". */
export declare function satisfies(release: string, range: string): boolean;
/** Packages installed in this mind, read from their own metadata facts. */
export declare function installedPackages(mind: MindBotV2): InstalledPackage[];
/** Installs or replaces a package. The package must be signed by a trusted key or match a pinned digest. */
export declare function installPackage(mind: MindBotV2, signed: SignedPackage, options?: InstallOptions): Promise<{
    id: string;
    release: string;
    digest: string;
    revision: string;
    changed: boolean;
    previous?: undefined;
} | {
    id: string;
    release: string;
    digest: string;
    revision: string;
    previous: string | undefined;
    changed: boolean;
}>;
/** Goes back to the release installed before the current one. The archive keeps its facts, meanings and clauses; its
 *  lessons come back only from `earlier`, that release itself (checked by its digest), else `lessons: false` says so
 *  (H8-124). */
export declare function rollbackPackage(mind: MindBotV2, id: string, earlier?: SignedPackage): Promise<{
    id: string;
    release: string;
    revision: string;
    lessons: boolean;
}>;
/** Removes a package and everything it taught. Refused while another installed package needs it. */
export declare function uninstallPackage(mind: MindBotV2, id: string): Promise<void>;
/** Installs packages in an order that puts each dependency first. */
export declare function installAll(mind: MindBotV2, packages: SignedPackage[], options: (pkg: EducationPackage) => InstallOptions): Promise<({
    id: string;
    release: string;
    digest: string;
    revision: string;
    changed: boolean;
    previous?: undefined;
} | {
    id: string;
    release: string;
    digest: string;
    revision: string;
    previous: string | undefined;
    changed: boolean;
})[]>;
