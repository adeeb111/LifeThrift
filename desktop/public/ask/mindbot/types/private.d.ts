type Kind = 'IP address' | 'MAC address' | 'key' | 'password' | 'email address' | 'phone number' | 'serial number' | 'host name';
/** The private details in a text: what each is, and where (each place it is). */
export declare function privateIn(text: string): {
    kind: Kind;
    value: string;
    at: number;
    end: number;
}[];
/** The text with the private details `which` takes replaced by what each is ("[email address]"), at the places they
 *  are (never inside another word or address that holds the same letters, review 1, T11-20). */
export declare function hidePrivate(text: string, which: (p: {
    kind: Kind;
    value: string;
}) => boolean, mark?: (k: Kind) => string): {
    text: string;
    hid: Kind[];
};
/** The text with each private detail replaced by what it is ("[IP address]"), keeping what `typed` holds and the
 *  kinds `question` asks for (never keys or passwords). */
export declare function masked(text: string, typed?: string, question?: string): {
    text: string;
    hid: Kind[];
};
export {};
