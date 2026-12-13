/** "a" or "an", by how the next word sounds ("an hour", "a university"). Null when it can't tell: a number, one
 *  letter, or capitals that may be said letter by letter or as a word ("an MBA", "a NASA"). */
export declare function article(next: string): 'a' | 'an' | null;
/** The text with code, links, e-mail addresses, paths and file names (and with `quotes`, what is in quotes) replaced
 *  by a filler of the same length, so positions still point at the same place in the text as written. */
export declare function mask(text: string, quotes: boolean): string;
/** MindBot's own sentence with the safe fixes made. What it quotes is left exactly as it is. */
export declare function tidyOwn(text: string): string;
