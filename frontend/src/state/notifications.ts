// Notices in the corner of the window. Three kinds:
//   done     something finished. Goes after 5 seconds, not while it's being
//            read (pointer or focus on it), and not if it says to stay.
//   problem  something went wrong. Stays until closed.
//   ongoing  still happening. Stays until endNotice() says it's over.
// What a page already shows doesn't need one of these.

import { createStore } from "../lib/store";
import { listen } from "../tauri";
import { settings } from "./settings";

export interface Notice {
  /** Names what it's about. A second notice with the same key replaces the first. */
  key: string;
  kind: "done" | "problem" | "ongoing";
  text: string;
  /** Why, or what to do about it. */
  why?: string;
  action?: { label: string; run: () => void };
  /** A finished one that waits to be closed: undoing something the user
   *  didn't do themselves, and may not have seen happen. */
  stay?: boolean;
}

export interface ShownNotice extends Notice {
  id: number;
  removing: boolean;
}

export const MAX_SHOWN = 3;
const DONE_MS = 5000;
const FADE_MS = 150;

export const notifications = createStore({ items: [] as ShownNotice[] });

let nextId = 1;
const timers = new Map<number, ReturnType<typeof setTimeout>>();

function stopTimer(id: number) {
  clearTimeout(timers.get(id));
  timers.delete(id);
}

const forget = (id: number) => {
  stopTimer(id);
  notifications.set(({ items }) => ({ items: items.filter((n) => n.id !== id) }));
};

export function notify(notice: Notice) {
  if (notice.kind === "done" && settings.get().values.onlyProblems) return;

  const items = notifications.get().items.filter((n) => n.key !== notice.key);
  const id = nextId++;
  items.push({ ...notice, id, removing: false });
  // Finished jobs make way. Problems wait their turn instead (see the
  // component), so none is ever lost.
  while (items.length > MAX_SHOWN) {
    const oldest = items.findIndex((n) => n.kind === "done");
    if (oldest === -1) break;
    items.splice(oldest, 1);
  }
  for (const timer of [...timers.keys()]) if (!items.some((n) => n.id === timer)) stopTimer(timer);
  notifications.set({ items });
  if (items.some((n) => n.id === id)) releaseNotice(id);
}

/** Fades one out, then takes it away. */
export function closeNotice(id: number) {
  const notice = notifications.get().items.find((n) => n.id === id);
  if (!notice || notice.removing) return;
  stopTimer(id);
  notifications.set(({ items }) => ({ items: items.map((n) => (n.id === id ? { ...n, removing: true } : n)) }));
  setTimeout(() => forget(id), FADE_MS);
}

/** Says that what the notice was about is over. */
export function endNotice(key: string) {
  for (const notice of notifications.get().items) if (notice.key === key) closeNotice(notice.id);
}

/** Keeps one up while it's being read. */
export const holdNotice = stopTimer;

export function releaseNotice(id: number) {
  const notice = notifications.get().items.find((n) => n.id === id);
  if (notice?.kind !== "done" || notice.stay || notice.removing) return;
  stopTimer(id);
  timers.set(id, setTimeout(() => closeNotice(id), DONE_MS));
}

settings.subscribe(() => {
  if (!settings.get().values.onlyProblems) return;
  for (const notice of notifications.get().items) if (notice.kind === "done") closeNotice(notice.id);
});

// The backend unpacks the VIN database the first time the app starts.
listen<"unpacking" | "ready" | "failed">("vin-database", (state) => {
  if (state === "unpacking") {
    notify({ key: "vin-database", kind: "ongoing", text: "Unpacking the VIN database.", why: "This happens once. VIN decoding works when it's done." });
  } else if (state === "failed") {
    notify({ key: "vin-database", kind: "problem", text: "Couldn't unpack the VIN database.", why: "It needs 1.5 GB of free disk space. Restart OBDium to try again." });
  } else endNotice("vin-database");
});
