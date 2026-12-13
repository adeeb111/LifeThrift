import { Reply, Sources } from '../chat';
/** A problem with what the app looks after, measured by the app (Host.measure) when MindBot reads a problem or a
 *  what's-wrong question in the text (trouble.ts), or the app's own reading marks it one. The app's lines are the
 *  reply, as it wrote them; what MindBot knows of such problems follows; the app's longer check is offered, never
 *  run. Null when there is no hook, it isn't a problem, or the app can't measure this one. */
export declare function measuredTurn(text: string, src: Sources, note: (s: string) => void, last?: boolean): Promise<Reply | null>;
export declare function respondTo(text: string, src: Sources): Promise<Reply>;
