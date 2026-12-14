import { type Context, type Understood } from './host';
export declare const PROPOSE_MS = 8000;
type Proposed = Understood & {
    from: 'memory' | 'model' | 'rules';
};
export declare const propose: (text: string, ctx?: Context, o?: {
    model?: boolean;
    ask?: (system: string, user: string, schema: object) => Promise<string | null>;
}) => Promise<Proposed>;
export {};
