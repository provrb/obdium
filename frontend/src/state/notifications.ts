import { createStore } from "../lib/store";
import { settings } from "./settings";

export interface Notice {
  id: number;
  title: string;
  desc: string;
  removing: boolean;
}

export const notifications = createStore({ items: [] as Notice[] });

let nextId = 1;

function remove(id: number) {
  const notice = notifications.get().items.find((n) => n.id === id);
  if (!notice || notice.removing) return;

  // Fade out (0.2 s), then take it away.
  notifications.set(({ items }) => ({
    items: items.map((n) => (n.id === id ? { ...n, removing: true } : n)),
  }));
  setTimeout(() => {
    notifications.set(({ items }) => ({ items: items.filter((n) => n.id !== id) }));
  }, 200);
}

export const removeNotification = remove;

export function addNotification(title: string, desc?: string | null) {
  console.log("created notification", title, desc);
  if (settings.get().values.hideNotifications) return;

  const id = nextId++;
  notifications.set(({ items }) => ({
    items: [...items, { id, title, desc: desc ?? "", removing: false }],
  }));

  // At most three at a time: the oldest makes way.
  const { items } = notifications.get();
  if (items.length > 3) remove(items.find((n) => !n.removing)!.id);

  setTimeout(() => remove(id), 6000);
}
