export interface Secret {
    value: string;
    at: number;
    end: number;
    named?: string;
}
/** Whether a text may hold a secret (a cheap look; secretsIn says for sure). */
export declare const maySecret: (text: string) => boolean;
/** The secrets in a text, each with where it is. */
export declare function secretsIn(text: string): Secret[];
/** The text with every secret's value replaced ("[hidden]"); the name it was given stays. */
export declare function hideSecrets(text: string, mark?: string): string;
/** Documents as MindBot reads them: every secret's value hidden before any reader learns from them, searches them or
 *  quotes them (review 1, H1-2). A document with none is the same object. */
export declare function withoutSecrets<D extends {
    units: {
        text: string;
    }[];
}>(docs: D[]): D[];
