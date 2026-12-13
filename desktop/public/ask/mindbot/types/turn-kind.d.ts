/** The language a message is in when it is clearly not English and written in Latin letters ('es', 'fr', 'pt', 'de',
 *  'it'), else null. Clear means most of its words: one borrowed word is still English. */
export declare function notEnglish(text: string): string | null;
/** A request to do something now, not something to keep ("run a speed test", "switch to roast mood"). */
export declare function askedToDo(text: string): boolean;
