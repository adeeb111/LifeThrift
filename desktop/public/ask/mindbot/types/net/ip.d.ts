export type Fam = 4 | 6;
export interface Net {
    fam: Fam;
    addr: bigint;
    len: number;
}
export declare const maskOf: (f: Fam, len: number) => bigint;
export declare const networkOf: (n: Net) => bigint;
export declare const lastOf: (n: Net) => bigint;
export declare const sizeOf: (n: Net) => bigint;
/** "192.168.1.10" as a number, or null. Leading zeros are refused: "010" means octal to some tools and decimal to
 *  others, so it is not guessed. */
export declare function v4(s: string): bigint | null;
export declare const v4Text: (n: bigint) => string;
/** "2001:db8::1" (and "::ffff:192.0.2.1", and a zone such as "fe80::1%eth0") as a number, or null. */
export declare function v6(s: string): bigint | null;
/** RFC 5952 text: lower case, the longest run of two or more zero groups as "::" (the first of equal runs). */
export declare function v6Text(n: bigint): string;
export declare const v6Full: (n: bigint) => string;
export declare const addrText: (f: Fam, n: bigint) => string;
export declare const netText: (n: Net) => string;
/** A dotted mask's prefix length ("255.255.255.192" is 26), or null when its ones are not all on the left. */
export declare function maskLen(s: string): number | null;
/** A wildcard (Cisco ACL "0.0.0.63") as a prefix length, or null. */
export declare function wildLen(s: string): number | null;
/** "10.0.0.5/24", "10.0.0.5 255.255.255.0", "10.0.0.5 mask 255.255.255.0", "2001:db8::/32", a bare address (as /32
 *  or /128). Null when it is none of these. */
export declare function parseNet(s: string): Net | null;
/** What kind of address this is: private, public, loopback, link-local, documentation… */
export declare function kindOf(f: Fam, a: bigint): string;
/** The old class of an IPv4 address (classes went out with CIDR in 1993, but people still ask). */
export declare function classOf(a: bigint): string;
export declare const count: (n: bigint) => string;
/** Usable host addresses: all but the network and broadcast address, except /31 (two, point-to-point, RFC 3021) and
 *  /32 (the one). IPv6 has no broadcast: every address counts (the all-zeros one is the subnet-router anycast). */
export declare function usable(n: Net): bigint;
export interface Row {
    k: string;
    v: string;
}
/** Everything about one subnet, as rows of a table. */
export declare function subnetRows(n: Net): Row[];
/** Is the address (or the whole network b) inside network a? */
export declare const contains: (a: Net, b: Net) => boolean;
/** A network cut into subnets of a longer prefix: the first `limit`, and how many there are in all. */
export declare function split(n: Net, len: number, limit?: number): {
    nets: Net[];
    total: bigint;
} | null;
/** The longest prefix for a subnet that holds this many hosts (IPv4: two addresses go to network and broadcast, so
 *  a /30 at the least; a point-to-point link may use a /31, which is said where it applies). */
export declare function prefixForHosts(hosts: number, fam?: Fam): number | null;
/** The prefix for this many equal subnets of n (each the largest that fits). */
export declare const prefixForCount: (n: Net, k: number) => number | null;
/** The smallest single network that holds them all (a summary route), and the exact join of them (adjacent and
 *  nested networks merged, nothing added). */
export declare function summarize(nets: Net[]): {
    supernet: Net;
    exact: Net[];
} | null;
/** Subnets for groups of hosts, largest first, packed into one network (VLSM). Null when they do not fit. */
export declare function vlsm(n: Net, hosts: number[]): {
    want: number;
    net: Net;
}[] | null;
export interface Route {
    net: Net;
    via?: string;
    dev?: string;
    metric?: number;
    line: string;
}
/** The route a packet to this address takes: the longest matching prefix, then the lowest metric. */
export declare function lookup(routes: Route[], a: Net): Route | null;
/** Will this host reach its gateway? [ok, words] */
export declare function gatewayCheck(host: Net, gw: bigint): [boolean, string];
