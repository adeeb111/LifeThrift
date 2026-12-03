// The lock shared with the PC (crypto/src/phone.rs): PBKDF2-SHA256 + AES-256-GCM,
// both built into every phone browser, so nothing extra is downloaded.
//   "LTPH" | ver 1 | kind | iterations u32 BE | salt 16 | iv 12 | ciphertext+tag
// The 38-byte header is the AAD. Kind 1 = summary from the PC, 2 = receipt photo.
export const HEADER = 38;
export const SUMMARY = 1;
export const RECEIPT = 2;

// WebCrypto wants plain ArrayBuffer-backed views.
const ab = (b: Uint8Array) => b as Uint8Array<ArrayBuffer>;

export interface Head { kind: number; iterations: number; salt: Uint8Array }
export interface PhoneKey { key: CryptoKey; salt: Uint8Array; iterations: number }

export function peek(b: Uint8Array): Head {
  const ok = b.length >= HEADER + 16 && b[0] === 0x4c && b[1] === 0x54 && b[2] === 0x50 && b[3] === 0x48 && b[4] === 1;
  if (!ok) throw new Error("That isn't a LifeThrift summary. Pick LifeThrift.ltphone.");
  const iterations = new DataView(b.buffer, b.byteOffset + 6, 4).getUint32(0);
  if (iterations < 100_000 || iterations > 5_000_000) throw new Error("That file looks damaged.");
  return { kind: b[5], iterations, salt: b.slice(10, 26) };
}

export async function derive(passphrase: string, salt: Uint8Array, iterations: number): Promise<PhoneKey> {
  const base = await crypto.subtle.importKey("raw", new TextEncoder().encode(passphrase), "PBKDF2", false, ["deriveKey"]);
  // Not extractable: the key can be kept on this phone but never read back out.
  const key = await crypto.subtle.deriveKey({ name: "PBKDF2", hash: "SHA-256", salt: ab(salt), iterations }, base, { name: "AES-GCM", length: 256 }, false, ["encrypt", "decrypt"]);
  return { key, salt, iterations };
}

export const sameSalt = (k: PhoneKey, h: Head) => k.iterations === h.iterations && k.salt.length === h.salt.length && k.salt.every((x, i) => x === h.salt[i]);

export async function open(k: PhoneKey, b: Uint8Array, kind: number): Promise<Uint8Array> {
  const h = peek(b);
  if (h.kind !== kind) throw new Error("Wrong kind of file.");
  if (!sameSalt(k, h)) throw new Error("wrong passphrase");
  try {
    return new Uint8Array(await crypto.subtle.decrypt({ name: "AES-GCM", iv: ab(b.slice(26, HEADER)), additionalData: ab(b.slice(0, HEADER)) }, k.key, ab(b.slice(HEADER))));
  } catch {
    throw new Error("wrong passphrase");
  }
}

export async function seal(k: PhoneKey, kind: number, plain: Uint8Array): Promise<Uint8Array> {
  const head = new Uint8Array(HEADER);
  head.set([0x4c, 0x54, 0x50, 0x48, 1, kind]);
  new DataView(head.buffer).setUint32(6, k.iterations);
  head.set(k.salt, 10);
  head.set(crypto.getRandomValues(new Uint8Array(12)), 26);
  const ct = new Uint8Array(await crypto.subtle.encrypt({ name: "AES-GCM", iv: head.slice(26), additionalData: head }, k.key, ab(plain)));
  const out = new Uint8Array(HEADER + ct.length);
  out.set(head);
  out.set(ct, HEADER);
  return out;
}
