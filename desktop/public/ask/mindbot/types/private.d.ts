type Kind = 'IP address' | 'MAC address' | 'key' | 'password' | 'email address' | 'phone number' | 'serial number' | 'host name';
/** The private details in a text: what each is and where. */
export declare function privateIn(text: string): {
    kind: Kind;
    value: string;
}[];
/** The text with each private detail replaced by what it is ("[IP address]"), keeping what `typed` holds and the
 *  kinds `question` asks for (never keys or passwords). */
export declare function masked(text: string, typed?: string, question?: string): {
    text: string;
    hid: Kind[];
};
export {};
