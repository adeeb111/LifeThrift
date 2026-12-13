import { type Context, type Understood } from './host';
export type { Context, Understood };
export declare const understand: (text: string, ctx?: Context) => Promise<Understood>;
export declare const labelOf: (id: string) => Promise<string>;
