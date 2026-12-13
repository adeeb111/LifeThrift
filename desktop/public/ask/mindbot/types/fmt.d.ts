/** What `date.toLocaleDateString(locale, o)` or `toLocaleTimeString` gives, when `o` names the fields to show. */
export declare function dateText(d: Date | number, locale: string, o?: Intl.DateTimeFormatOptions): string;
/** What `n.toLocaleString(locale, o)` gives. */
export declare function numText(n: number, locale: string, o?: Intl.NumberFormatOptions): string;
