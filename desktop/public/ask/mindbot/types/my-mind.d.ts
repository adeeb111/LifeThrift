import { type Part } from './memory';
export interface MindFact {
    id: string;
    s: string;
    rel: string;
    o: string;
    at: number;
    negated?: boolean; /** said as MindBot says it ('Your car is a Civic', 'John manages Sarah') */
    label?: string;
}
export interface MindNode {
    id: string;
    label: string;
    kind: 'you' | 'person' | 'thing';
    links: number;
}
export interface MindLink {
    from: string;
    to: string;
    label: string;
    fact: string;
}
export interface Mind {
    facts: MindFact[];
    taught: {
        q: string;
        a: string;
        at: number;
    }[];
    words: {
        term: string;
        means: string;
    }[];
    /** the rest of what you told it: what to call you, notes to remember, your dates, reminders, its lines */
    notes: {
        q: string;
        label: string;
        at: number;
    }[];
    parts: {
        part: Part;
        used: number;
        budget: number;
        count: number;
    }[];
    map: {
        nodes: MindNode[];
        links: MindLink[];
    };
    /** true when what it keeps could not be read just now: the lists may be short or empty for that reason, not because
     *  nothing is kept (review 1, T7-12) */
    unread?: boolean;
}
export type MindChange = {
    forgetFact: string;
} | {
    correctFact: {
        id: string;
        o: string;
    };
} | {
    forgetTaught: string;
} | {
    forgetWord: string;
} | {
    forgetNote: string;
};
/** At most this many points on the map (the ones with the most links): a map past that is a list. */
export declare const MAP_MAX = 40;
/** The facts as a map: "you" in the middle, each fact a link from its subject to what it names. Notes of the shape
 *  "My sister is Mia" (kept when you said so) are links too. */
export declare function mapOf(facts: MindFact[], notes?: {
    label: string;
}[]): Mind['map'];
export declare function mindNow(): Mind;
/** One change from the app; false when what it names is not kept. */
export declare function changeMind(c: MindChange): boolean;
