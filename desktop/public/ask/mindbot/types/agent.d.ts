import { type Context, type Understood } from './host';
export declare const propose: (text: string, ctx?: Context, o?: {
    model?: boolean;
    ask?: (system: string, user: string, schema: object) => Promise<string | null>;
}) => Promise<Understood & {
    from: 'memory' | 'model' | 'rules';
}>;
