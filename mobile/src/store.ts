// What this phone keeps between visits, in the browser's own storage:
//   "file"  the locked summary as it came from the PC (still locked)
//   "key"   the unlock key, only if "Remember on this phone" is on (not extractable)
// Nothing is unlocked at rest; "Forget this phone" clears both.
import type { PhoneKey } from "./lock";

const DB = "lifethrift", STORE = "kv";

function db(): Promise<IDBDatabase> {
  return new Promise((ok, bad) => {
    const r = indexedDB.open(DB, 1);
    r.onupgradeneeded = () => r.result.createObjectStore(STORE);
    r.onsuccess = () => ok(r.result);
    r.onerror = () => bad(r.error);
  });
}

async function run<T>(mode: IDBTransactionMode, f: (s: IDBObjectStore) => IDBRequest): Promise<T | undefined> {
  try {
    const d = await db();
    return await new Promise((ok, bad) => {
      const req = f(d.transaction(STORE, mode).objectStore(STORE));
      req.onsuccess = () => ok(req.result as T);
      req.onerror = () => bad(req.error);
    });
  } catch {
    return undefined; // private browsing or storage turned off: works, just doesn't remember
  }
}

export const getFile = () => run<Uint8Array>("readonly", (s) => s.get("file"));
export const putFile = (b: Uint8Array) => run("readwrite", (s) => s.put(b, "file"));
export const getKey = () => run<PhoneKey>("readonly", (s) => s.get("key"));
export const putKey = (k: PhoneKey) => run("readwrite", (s) => s.put(k, "key"));
export const forgetKey = () => run("readwrite", (s) => s.delete("key"));
// A newer summary that hasn't been opened yet (the passphrase changed on the PC).
export const getPending = () => run<Uint8Array>("readonly", (s) => s.get("pending"));
export const putPending = (b: Uint8Array) => run("readwrite", (s) => s.put(b, "pending"));
export const clearPending = () => run("readwrite", (s) => s.delete("pending"));
export const forgetAll = () => run("readwrite", (s) => s.clear());
