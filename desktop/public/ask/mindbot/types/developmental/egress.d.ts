export type Outgoing = {
    to: string;
    what: string;
    data: unknown;
};
/** The host's answer for one call: true lets this payload go, anything else keeps it. */
export type Egress = (outgoing: Outgoing) => boolean | Promise<boolean>;
/** Whether `data` may go to `to` now: the host was asked for this call and said yes, and it holds no secret. */
export declare function mayLeave(allow: Egress | undefined, outgoing: Outgoing): Promise<boolean>;
/** Loopback: the same device. */
export declare const onDevice: (hostname: string) => boolean;
