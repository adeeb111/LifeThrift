import type { Item } from './contracts';
/** At most this many facts about other people stay in memory for reasoning over them all (the newest); every fact
 *  about you stays. A question about one thing reads its own page, whatever the size. */
export declare const RESIDENT_FACTS = 4096;
declare const all: () => Item[];
export declare const saidFacts: typeof all;
export declare function forgetSaid(id: string): void;
export declare const relOf: (w: string) => string;
/** A fact you stated, or null. `fix`: it corrects one said before ("actually", "no wait"). */
export declare function tellOf(text: string): {
    s: string;
    rel: string;
    o: string;
    fix: boolean;
    neg?: boolean;
} | null;
/** "my password is ...", "my PIN is ...": never kept, and said plainly. Where it is kept ("my password is in the
 *  drawer") is not the secret. */
export declare const secretSaid: (text: string) => boolean;
export declare const SECRET = "I don't keep passwords, PINs or card numbers, even when you tell me. A password manager is the safe place for them.";
/** Keeps a fact you stated; a newer one for the same subject and relation replaces the older (one value each, except
 *  people relations, where Sarah can manage two people). */
export declare function tell(f: {
    s: string;
    rel: string;
    o: string;
    neg?: boolean;
}, said: string): Item;
/** A comparison that the ones you told me before already turn round ("Lee is older than Sam" after "Sam is older than
 *  Kim" and "Kim is older than Lee"): what it clashes with, said, or null. The direct reverse is a correction. */
export declare function clashOf(f: {
    s: string;
    rel: string;
    o: string;
}): string | null;
/** "forget my car", "forget that John manages Sarah": how many facts went; 0 when it names a fact none of which was
 *  kept; null when it is not about a fact you stated. */
export declare function forgetOf(text: string): number | null;
/** What a question asks about you, from what you said: { rel } of "you", or null when it isn't one. */
export declare function askOf(text: string): {
    s: string;
    rel: string;
} | null;
/** A question about someone of yours by what they are to you ("how old is my sister?"), with their name in its place
 *  ("how old is Anna?"), when you told me who they are; else null. "Who is my sister" itself is askOf's. */
export declare function namedOf(text: string): string | null;
/** Everything you told me about you and your people, forgotten (the facts, from the paged store and the old key).
 *  How many went. */
export declare function forgetAllSaid(): number;
/** Someone you told me about: a fact with them in it, or one of your people by that name. */
export declare const knownPerson: (name: string) => boolean;
/** The facts of one subject and relation, oldest first (one page of the store read, however many are kept). */
export declare const factsOf: (s: string, rel: string) => Item[];
/** The answer to a question about you from what you said (worded by compose.ts), or how to say it isn't known. */
export declare function answerAbout(q: {
    s: string;
    rel: string;
}): {
    text: string;
    found: boolean;
};
/** What a stated fact is said back as, when kept. */
export declare function keptLine(f: {
    s: string;
    rel: string;
    o: string;
    neg?: boolean;
}): string;
export {};
