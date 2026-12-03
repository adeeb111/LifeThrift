// The only way the UI reaches data: one call into Rust. No money math happens here.
import { invoke } from "@tauri-apps/api/core";
import { open, save } from "@tauri-apps/plugin-dialog";

export async function call<T = any>(method: string, args: Record<string, unknown> = {}): Promise<T> {
  return invoke<T>("api", { method, args });
}

/** Send a typed command to a module (core validates and audits it). */
export function exec(module: string, body: Record<string, unknown>) {
  return call("execute", { command: { module, body } });
}

export async function pickFile(name: string, extensions: string[]): Promise<string | null> {
  const p = await open({ multiple: false, directory: false, filters: [{ name, extensions }] });
  return typeof p === "string" ? p : null;
}

export async function pickFolder(): Promise<string | null> {
  const p = await open({ multiple: false, directory: true });
  return typeof p === "string" ? p : null;
}

export async function saveFile(defaultPath: string, name: string, extensions: string[]): Promise<string | null> {
  return (await save({ defaultPath, filters: [{ name, extensions }] })) ?? null;
}
