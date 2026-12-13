type Place = {
    zone: string;
    name: string;
} | {
    unclear: string;
    name: string;
} | null;
/** The zone a place or abbreviation names, or why it can't be said. */
export declare function placeZone(words: string): Place;
/** The UTC offset of a zone at a moment, in minutes (Toronto in winter: -300). */
export declare function offsetAt(zone: string, at: Date): number;
/** The answer to a question about time in places, or null when the message is not one, or names a place it can't
 *  find (then the rest of Ask answers, or says it doesn't know). */
export declare function zoneAnswer(text: string, now: Date): string | null;
export {};
