import * as I from './ip';
type Out = {
    text: string;
    note: string;
} | null;
/** An answer, or null when the question isn't one of these. */
export declare function askNet(raw: string, routes?: I.Route[]): Out;
export {};
