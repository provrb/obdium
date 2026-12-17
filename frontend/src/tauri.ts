// The only module that talks to Tauri. Event names and payloads are the
// backend's contract (backend/src/bridge/events.rs and friends) and must not
// change in the port.

import { emit as tauriEmit, listen as tauriListen } from "@tauri-apps/api/event";
import { save } from "@tauri-apps/plugin-dialog";
import { writeFile } from "@tauri-apps/plugin-fs";
import { open } from "@tauri-apps/plugin-shell";

export function emit(event: string, payload?: unknown): void {
  tauriEmit(event, payload).catch((error) => console.error(`emit ${event}:`, error));
}

/** Listens for a backend event for the life of the app. */
export function listen<T>(event: string, handler: (payload: T) => void): void {
  tauriListen<T>(event, (e) => handler(e.payload)).catch((error) =>
    console.error(`listen ${event}:`, error),
  );
}

/** Asks where to save, as the app's JSON exports do. Null if cancelled. */
export async function chooseSavePath(options: {
  title: string;
  defaultPath: string;
  filters: { name: string; extensions: string[] }[];
}): Promise<string | null> {
  return save(options);
}

/** Tauri 2 writes bytes; text is encoded as UTF-8. */
export function writeText(path: string, text: string): Promise<void> {
  return writeFile(path, new TextEncoder().encode(text));
}

/** Opens a web page in the user's browser, not the app window. */
export function openInBrowser(url: string | undefined): void {
  if (url) open(url).catch((error) => console.error("open:", error));
}

export const sleep = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));
