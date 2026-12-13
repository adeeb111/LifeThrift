/** The documents (paths) a learned word came from, '*' for many, [] when it can't be traced. */
export declare function taughtBy(word: string): string[] | '*';
/** Every document path the learned words came from. */
export declare const vocabSources: () => string[];
/** Takes out the words only one document taught (forget.ts): an acronym spelled out only there, a word only it used,
 *  and that word from other words' neighbours. A word another document also taught stays. Word meanings learned by an
 *  older version, which can't be traced to a document, all go (they are learned again from the files left). Whether
 *  anything went. */
export declare function forgetVocabFrom(path: string): Promise<boolean>;
