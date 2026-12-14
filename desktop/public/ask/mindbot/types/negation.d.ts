/** The match of `re` in `text` that is said as so, or null: one whose clause has no "no" before it (a match that says
 *  its own no, "not working", "doesn't load", is so as it is), that is not followed by "-free", and, with `event`, whose
 *  clause does not call it off or put it in the past. */
export declare function saidSo(text: string, re: RegExp, event?: boolean): RegExpExecArray | null;
