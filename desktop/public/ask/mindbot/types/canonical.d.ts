/** Whether a text could have a form canonical() changes: cheap, so most messages never load this module. */
export declare const MAYBE: RegExp;
/** The statement in the form the readers of told knowledge read; the text as it was when there is nothing to change. */
export declare function canonical(text: string): Promise<string>;
