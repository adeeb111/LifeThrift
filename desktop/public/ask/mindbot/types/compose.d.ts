export type Style = 'short' | 'full';
export interface Fact {
    s: string;
    rel: string;
    o: string;
    neg?: boolean;
}
export type Plan = 
/** one or more facts about the same thing ("Sarah and Omar manage David") */
{
    say: 'facts';
    facts: Fact[]; /** the side the question already named, left out when brief */
    given?: 's' | 'o';
}
/** nothing known: what isn't, said plainly */
 | {
    say: 'unknown';
    s: string;
    rel: string;
}
/** a chain from one to another ("John is above David, through Sarah") */
 | {
    say: 'chain';
    top: string;
    bottom: string;
    via: string[];
    asked: 'yes-no' | 'direct';
}
/** amounts added or compared, each with where it came from */
 | {
    say: 'amounts';
    op: 'sum' | 'difference' | 'more' | 'less' | 'is-more' | 'is-less';
    a: {
        label: string;
        v: number;
    };
    b: {
        label: string;
        v: number;
    };
    unit: string;
};
/** Network properties of a thing or of you ("Router A's IP address", "your gateway"), as they are said. */
export declare const NET_LABEL: Record<string, string>;
/** How you like answers: short when you said so (said.ts keeps "you · prefers · short answers"). Read from the one
 *  store directly, so that every reply does not load said.ts and what it reads with. */
export declare function styleNow(): Style;
/** The plan said in words, in the style asked. */
export declare function realize(p: Plan, style?: Style): string;
/** Does the sentence still say the plan? Names and values in it, a no kept a no, numbers kept. */
export declare function keeps(p: Plan, sentence: string): boolean;
/** The plan said in words, checked; if the wording ever loses the meaning, the facts are said plainly instead. */
export declare function compose(p: Plan, style?: Style): string;
