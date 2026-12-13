/** The labels that say who did something to a document, by the verb that asks for it */
export declare const WHO_LABELS: [RegExp, string][];
/** What each kind of answer is labelled in a document */
export declare const LABELS: Record<'who' | 'amount' | 'date' | 'count', RegExp>;
/** The kinds of a thing a question can name ("the wifi password", "the account number"): a line that names another
 *  kind of the same thing is not the answer */
export declare const KIND_WORDS_ASKED = "password|passcode|passphrase|pin|code|key|number|address|account";
