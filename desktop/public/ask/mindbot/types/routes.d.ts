/** A question's shape: lower case, numbers and addresses as #, without punctuation or "please". */
export declare function shapeOf(text: string): string;
/** The pack that answered a question of this shape last time, or null. */
export declare function routeOf(text: string): string | null;
/** Remember which pack answered. */
export declare function routed(text: string, pack: string): void;
/** The route led nowhere this time: forget it. */
export declare function unroute(text: string): void;
