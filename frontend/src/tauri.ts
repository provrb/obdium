// The only module that talks to Tauri. Event names and payloads are the
// backend's contract (backend/src/bridge/events.rs and friends) and must not
// change in the port.
//
// Everything goes through a `Bridge`, which is Tauri in the app. The design
// prototype (frontend/prototype) swaps in a mock bridge so the same screens
// run in a plain browser.

import { invoke as tauriInvoke } from "@tauri-apps/api/core";
import { emit as tauriEmit, listen as tauriListen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { save } from "@tauri-apps/plugin-dialog";
import { writeFile } from "@tauri-apps/plugin-fs";
import { open } from "@tauri-apps/plugin-shell";

export interface SaveOptions {
  title: string;
  defaultPath: string;
  filters: { name: string; extensions: string[] }[];
}

/** The app's own window, for the title bar the app draws itself. */
export interface AppWindow {
  minimize(): void;
  toggleMaximize(): void;
  close(): void;
  /** Says whether it is maximized, now and on every change. Returns a stop. */
  onMaximized(handler: (maximized: boolean) => void): () => void;
}

export interface Bridge {
  window: AppWindow;
  emit(event: string, payload?: unknown): Promise<void>;
  listen<T>(event: string, handler: (payload: T) => void): Promise<unknown>;
  save(options: SaveOptions): Promise<string | null>;
  writeFile(path: string, bytes: Uint8Array): Promise<void>;
  open(url: string): Promise<void>;
  /** A backend command with one answer (only Spaces use these so far). */
  invoke<T>(command: string, args?: Record<string, unknown>): Promise<T>;
}

const failed = (what: string) => (error: unknown) => console.error(`window ${what}:`, error);

const tauriWindow: AppWindow = {
  minimize: () => void getCurrentWindow().minimize().catch(failed("minimize")),
  toggleMaximize: () => void getCurrentWindow().toggleMaximize().catch(failed("maximize")),
  close: () => void getCurrentWindow().close().catch(failed("close")),
  onMaximized(handler) {
    const win = getCurrentWindow();
    let stopped = false;
    const check = () => win.isMaximized().then((on) => !stopped && handler(on)).catch(failed("state"));
    void check();
    const listening = win.onResized(check);
    return () => {
      stopped = true;
      listening.then((stop) => stop()).catch(failed("state"));
    };
  },
};

const tauriBridge: Bridge = {
  window: tauriWindow,
  emit: (event, payload) => tauriEmit(event, payload),
  listen: (event, handler) => tauriListen(event, (e) => handler(e.payload as never)),
  save: (options) => save(options),
  writeFile: (path, bytes) => writeFile(path, bytes),
  open: (url) => open(url),
  invoke: (command, args) => tauriInvoke(command, args),
};

let bridge: Bridge = tauriBridge;

/** Replaces Tauri. Must run before any module that listens is imported. */
export function useBridge(replacement: Bridge) {
  bridge = replacement;
}

export const appWindow = () => bridge.window;

export function emit(event: string, payload?: unknown): void {
  bridge.emit(event, payload).catch((error) => console.error(`emit ${event}:`, error));
}

/** Listens for a backend event for the life of the app. */
export function listen<T>(event: string, handler: (payload: T) => void): void {
  bridge.listen<T>(event, handler).catch((error) => console.error(`listen ${event}:`, error));
}

/** Asks where to save, as the app's JSON exports do. Null if cancelled. */
export function chooseSavePath(options: SaveOptions): Promise<string | null> {
  return bridge.save(options);
}

/** Tauri 2 writes bytes; text is encoded as UTF-8. */
export function writeText(path: string, text: string): Promise<void> {
  return bridge.writeFile(path, new TextEncoder().encode(text));
}

/** Opens a web page in the user's browser, not the app window. */
export function openInBrowser(url: string | undefined): void {
  if (url) bridge.open(url).catch((error) => console.error("open:", error));
}

/** Calls a backend command. Rejects with whatever the backend refused with. */
export function invoke<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  return bridge.invoke<T>(command, args);
}

export const sleep = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));
