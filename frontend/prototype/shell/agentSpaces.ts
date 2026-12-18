// What happens on screen when an agent changes a Space: the sidebar and the
// open Space follow at once, and a notice says what happened and takes it back.

import * as api from "../../src/spaces/api";
import type { SpaceDocument } from "../../src/spaces/types";
import { notifications, notify } from "../../src/state/notifications";
import { settings } from "../../src/state/settings";
import { listen } from "../../src/tauri";
import { forgetDocument, refreshDocument } from "../space/document";
import { loadLibrary, reportSpacesError } from "./library";
import { nav, openPage, openSpace } from "./nav";

interface SpaceChange {
  kind: "created" | "changed" | "deleted" | "restored";
  id: string;
  name: string;
  revision: number;
  /** For a change: the Space as it was. */
  previous: SpaceDocument | null;
}

const keyFor = (id: string) => `agent-space-${id}`;

/** What Undo goes back to. An agent often works in several steps, so while
 *  the notice is up that is the Space as it was before the first. */
const before = new Map<string, { doc: SpaceDocument; now: number; shown: boolean }>();

function undoPoint({ id, previous, revision }: SpaceChange) {
  if (!previous) return null;
  const known = before.get(id);
  const up = !known?.shown || notifications.get().items.some((notice) => notice.key === keyFor(id) && !notice.removing);
  // Someone else changed it in between: their change isn't the agent's to undo.
  const doc = known && up && known.now === previous.revision ? known.doc : previous;
  const point = { doc, now: revision, shown: false };
  before.set(id, point);
  return point;
}

async function undoChange(id: string) {
  const point = before.get(id);
  if (!point) return;
  before.delete(id);
  try {
    // From the agent's version, so a later change by the user is refused
    // instead of lost.
    await api.save(point.doc, point.now);
    await loadLibrary();
    await refreshDocument(id);
  } catch (error) {
    reportSpacesError(error);
  }
}

listen<SpaceChange>("space-changed", async (change) => {
  const { kind, id, name } = change;
  const wasOpen = nav.get().openSpace === id;
  const point = undoPoint(change);
  if (kind === "deleted") {
    before.delete(id);
    if (wasOpen) openPage("library");
  }
  await loadLibrary();
  if (kind === "deleted") forgetDocument(id);
  else await refreshDocument(id);

  // Agents and everything about them can be hidden.
  if (settings.get().values.hideAi) return;
  const done = { created: "made", changed: "changed", deleted: "deleted", restored: "restored" }[kind];
  const action = {
    created: { label: "View", run: () => openSpace(id) },
    restored: { label: "View", run: () => openSpace(id) },
    changed: { label: "Undo", run: () => void undoChange(id) },
    deleted: {
      label: "Undo",
      run: () =>
        void api
          .restore(id)
          .then(loadLibrary)
          .then(() => wasOpen && openSpace(id))
          .catch(reportSpacesError),
    },
  }[kind];
  if (point) point.shown = true;
  notify({ key: keyFor(id), kind: "done", text: `Your agent ${done} ${name}.`, action, stay: kind === "deleted" || !!point });
});

// The window may have been reloaded in the middle of an edit.
void api.editing(null).catch(() => {});
