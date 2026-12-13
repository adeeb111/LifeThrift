export interface Passage {
    book: 'Meditations' | 'Enchiridion' | 'Discourses';
    where: string;
    text: string;
}
export declare const stoicPassages: () => Promise<Passage[]>;
export declare const AUTHOR: Record<Passage['book'], string>;
/** The lines Ask may add in conversation: exact words from Higginson's Enchiridion (1865), and where they are. */
export declare const LINES: {
    control: {
        text: string;
        where: string;
    };
    views: {
        text: string;
        where: string;
    };
    events: {
        text: string;
        where: string;
    };
};
/** No more Stoic lines in conversation ("no more quotes"); asking for one still works. */
export declare function quotesOff(off?: boolean): boolean;
/** The line to add after a reply of this kind, or null: at most once a day, and never when turned off. */
export declare function stoicLine(kind: string, now?: Date): string | null;
/** "a Stoic thought": a short passage, one of the plainest, different each time. */
export declare function thought(rnd?: () => number): Promise<{
    text: string;
    where: string;
    book: Passage['book'];
} | null>;
