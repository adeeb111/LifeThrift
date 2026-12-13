declare const units: {
    readonly m: {
        readonly dimension: "length";
        readonly scale: 1;
    };
    readonly km: {
        readonly dimension: "length";
        readonly scale: 1000;
    };
    readonly cm: {
        readonly dimension: "length";
        readonly scale: 0.01;
    };
    readonly s: {
        readonly dimension: "time";
        readonly scale: 1;
    };
    readonly ms: {
        readonly dimension: "time";
        readonly scale: 0.001;
    };
    readonly min: {
        readonly dimension: "time";
        readonly scale: 60;
    };
    readonly kg: {
        readonly dimension: "mass";
        readonly scale: 1;
    };
    readonly g: {
        readonly dimension: "mass";
        readonly scale: 0.001;
    };
    readonly "1": {
        readonly dimension: "scalar";
        readonly scale: 1;
    };
};
export type Unit = keyof typeof units;
export type Quantity = {
    value: number;
    unit: Unit;
};
declare const BASE: readonly ["m", "s", "kg", "A", "K", "mol", "bit"];
type Dims = Record<(typeof BASE)[number], number>;
export type Measure = {
    value: number;
    unit: string;
};
export declare class Genesis {
    static readonly version = 2;
    /** What is built in versus what MindBot must acquire. Built-in means a mechanism, never domain content. */
    static readonly inventory: Readonly<{
        version: 2;
        innate: string[];
        acquired: string[];
    }>;
    /** Convert between any two unit expressions with the same dimensions, for example km/h to m/s. */
    static convertMeasure(measure: Measure, target: string): Measure;
    /** Multiply or divide two measures; the unit of the result is written from both, for example "km*h" or "m/s". */
    static combine(left: Measure, op: "*" | "/", right: Measure): Measure;
    /** The dimensions of a unit expression in base units, for checking that a formula is consistent. */
    static dimensions(unit: string): Dims;
    static readonly primitives: readonly string[];
    static convert(quantity: Quantity, target: Unit): Quantity;
    static add(left: Quantity, right: Quantity): Quantity;
    static spatialRelation(left: {
        frame: string;
        coordinates: Quantity[];
    }, right: {
        frame: string;
        coordinates: Quantity[];
    }): {
        frame: string;
        axisOrder: number[];
        distance: {
            value: number;
            unit: "m";
        };
    };
    static temporalOrder(left: {
        start: number;
        end: number;
    }, right: {
        start: number;
        end: number;
    }): "after" | "before" | "overlaps";
}
export {};
