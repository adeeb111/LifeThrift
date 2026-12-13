import type { Reply, Sources } from '../chat';
/** The light lanes that answer this turn, or null for the whole way */
export declare function lightTurn(text: unknown, given: Sources): Promise<Reply | null>;
