import type { Item } from '../contracts.js';
export declare const MARKER = "mem.v2.migrated";
/** Items moved at most, each first use in a turn. */
export declare const STEP = 256;
interface Marker {
    v: 1;
    done: boolean;
    at: number;
    moved: number;
    from: string;
}
interface Glossed {
    term: string;
    means: string;
}
interface Pin {
    q: string;
    text: string;
    at: number;
    cites?: {
        path: string;
        name: string;
        where: string;
        page?: number;
    }[];
}
interface Card {
    q: string;
    a: string;
    at: number;
    year?: number;
}
interface Taught {
    q: string;
    a: string;
    at: number;
}
export declare const taughtItem: (t: Taught) => Item;
export declare const itemTaught: (x: Item) => Taught;
export declare const cardItem: (c: Card) => Item;
export declare const glossItem: (g: Glossed, at: number) => Item;
export declare const pinItem: (p: Pin) => Item;
export declare const itemCard: (x: Item) => Card;
export declare const itemGloss: (x: Item) => Glossed;
export declare const itemPin: (x: Item) => Pin;
export declare function personOf(text: string): {
    s: string;
    rel: string;
    o: string;
} | null;
/** The fact a kept note states, if it names someone: kept with the note, and gone with it. */
export declare function cardFact(c: Card): Item | null;
/** Moves up to `budget` items not in the store yet. True when nothing is left to move (and the marker says so). */
export declare function step(budget?: number): boolean;
/** Whether Ask reads the one store now. The first call in a namespace moves a step if the move isn't done. */
export declare function migrated(): boolean;
export declare const migration: () => Marker | null;
/** memory.ts saving life, glossary or pins: the store holds just this set (and the facts named in notes). */
export declare function mirror(part: 'life' | 'glossary' | 'pins', list: unknown[]): void;
export {};
