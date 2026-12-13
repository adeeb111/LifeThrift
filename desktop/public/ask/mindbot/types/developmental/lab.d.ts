export type Example = {
    text: string;
    relation: string;
    subject: string;
    object: string;
};
export type Meaning = {
    relation: string;
    subject: string;
    object: string;
};
export declare class DevelopmentalLab {
    private patterns;
    private blocked;
    private observations;
    private readonly enabled;
    constructor(enabled?: boolean);
    observe(e: Example): boolean;
    interpret(text: string): Meaning | undefined;
    reject(text: string): void;
    stats(): {
        observations: number;
        candidates: number;
        eligible: number;
    };
    clear(): void;
}
