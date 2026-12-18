// Saving something to a file the user picks, and saying how it went.

import { notify } from "../state/notifications";
import { chooseSavePath, invoke, writeText, type SaveOptions } from "../tauri";

/** The reason a write failed, from the system's own error. */
export function whyNotSaved(error: unknown): string {
  const message = String(error);
  const code = Number(/os error (\d+)/.exec(message)?.[1]);
  if (code === 5 || code === 13 || code === 30 || /denied|not permitted|forbidden/i.test(message)) return "OBDium isn't allowed to write there. Try another folder.";
  if (code === 112 || code === 28) return "The disk is full.";
  if (code === 32) return "Another program has that file open.";
  return message;
}

export function saidSaved(text: string, path: string) {
  notify({
    key: "save",
    kind: "done",
    text,
    action: { label: "Show in folder", run: () => void invoke("show_in_folder", { path }).catch((error) => console.error("show in folder:", error)) },
  });
}

export interface Save extends SaveOptions {
  /** What is being saved, inside a sentence: "the report". */
  what: string;
  /** Said when it worked: "Report saved." */
  saved: string;
  content: (path: string) => string;
}

export async function saveFile(save: Save): Promise<void> {
  const { what, saved, content, ...options } = save;
  const path = await chooseSavePath(options);
  if (!path) return;
  try {
    await writeText(path, content(path));
    saidSaved(saved, path);
  } catch (error) {
    notify({
      key: "save",
      kind: "problem",
      text: `Couldn't save ${what}.`,
      why: whyNotSaved(error),
      action: { label: "Try again", run: () => void saveFile(save) },
    });
  }
}
