// The prototype's stand-in for the backend's Space commands
// (backend/src/bridge/spaces.rs), kept in memory and lost on reload.
//
// It answers with the same shapes and follows the same rules as the Rust
// store where they show: new Spaces get a fresh id and revision 1, a save
// must name the revision it was made from, delete moves to a trash, pins
// and "opened" live in the index. It checks only the basics (name, widget
// count, the grid, overlaps); the full validation is Rust's, tested there.
// The preview uses browser file input and download instead of native dialogs.

import type { IndexEntry, LibraryView, LoadedSpace, SpaceDocument, SpacesError } from "../../src/spaces/types";

interface Stored {
  doc: SpaceDocument;
  pinned: boolean;
  openedAt: string | null;
}

const refuse = (code: SpacesError["code"], message: string, issue?: string): SpacesError => ({
  code,
  message,
  report: issue ? { issues: [{ path: "", code, severity: "error", message: issue }] } : undefined,
});

const now = () => new Date().toISOString().replace(/\.\d+Z$/, "Z");
const copy = <T>(value: T): T => structuredClone(value);

function check(doc: SpaceDocument) {
  const name = doc.meta.name.trim();
  if (!name || name.length > 80) throw refuse("invalid", "The Space has problems and wasn't saved", "A name of 1 to 80 characters is needed");
  const items = doc.layout.items;
  if (items.length > 200) throw refuse("invalid", "The Space has problems and wasn't saved", "At most 200 widgets");
  for (const item of items) {
    if (!doc.widgets[item.i]) throw refuse("invalid", "The Space has problems and wasn't saved", `Layout item ${item.i} has no widget`);
    if (item.x < 0 || item.y < 0 || item.w < 1 || item.h < 1 || item.x + item.w > 12) {
      throw refuse("invalid", "The Space has problems and wasn't saved", `Widget ${item.i} is outside the grid`);
    }
  }
  for (const [i, a] of items.entries()) {
    for (const b of items.slice(i + 1)) {
      if (a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h) {
        throw refuse("invalid", "The Space has problems and wasn't saved", `Widgets ${a.i} and ${b.i} overlap`);
      }
    }
  }
}

function entry(stored: Stored): IndexEntry {
  const { doc } = stored;
  return {
    id: doc.id,
    name: doc.meta.name,
    accent: doc.meta.accent ?? "grey",
    icon: doc.meta.icon ?? null,
    revision: doc.revision ?? 0,
    updatedAt: doc.meta.updatedAt,
    widgetCount: Object.keys(doc.widgets).length,
    layout: doc.layout.items.map(({ x, y, w, h, i }) => ({ x, y, w, h, kind: doc.widgets[i]?.kind ?? "unknown" })),
    readOnly: false,
    pinned: stored.pinned,
    openedAt: stored.openedAt,
  };
}

export function createMockSpaces(count: number) {
  const spaces = new Map<string, Stored>();
  const order: string[] = [];
  const trash = new Map<string, { stored: Stored; deletedAt: string }>();
  let seeded: Promise<void> | null = null;

  // The generated library, built the first time a command is called (the
  // modules it uses listen for backend events, so they load after the
  // bridge is in place).
  const seed = () =>
    (seeded ??= (async () => {
      const [{ generateSpaces }, { newDocument }, { templateWidgets }] = await Promise.all([
        import("../shell/library"),
        import("../space/convert"),
        import("../space/templates"),
      ]);
      for (const space of generateSpaces(count)) {
        const doc = newDocument(space.name, space.accent, templateWidgets(space.name, space.layout));
        const stamp = (ms: number) => new Date(ms).toISOString().replace(/\.\d+Z$/, "Z");
        doc.id = crypto.randomUUID();
        doc.revision = 1;
        doc.meta.createdAt = stamp(space.updatedAt);
        doc.meta.updatedAt = stamp(space.updatedAt);
        spaces.set(doc.id, { doc, pinned: space.pinned, openedAt: stamp(space.openedAt) });
        order.push(doc.id);
      }
    })());

  const find = (id: unknown) => {
    const stored = typeof id === "string" ? spaces.get(id) : undefined;
    if (!stored) throw refuse("not_found", "That Space doesn't exist (it may have been deleted)");
    return stored;
  };

  const commands: Record<string, (args: Record<string, unknown>) => unknown> = {
    spaces_library: (): LibraryView => ({
      index: {
        version: 1,
        spaces: order.map((id) => entry(spaces.get(id)!)),
        trash: [...trash.entries()].map(([id, t]) => ({ id, name: t.stored.doc.meta.name, deletedAt: t.deletedAt })),
      },
      quarantined: [],
    }),
    spaces_load: ({ id }): LoadedSpace => ({ doc: copy(find(id).doc), readOnly: false, migratedFrom: null, report: { issues: [] } }),
    spaces_create: ({ doc }) => {
      const made = copy(doc as SpaceDocument);
      made.id = crypto.randomUUID();
      made.revision = 1;
      made.meta.createdAt = made.meta.updatedAt = now();
      check(made);
      spaces.set(made.id, { doc: made, pinned: false, openedAt: null });
      order.unshift(made.id);
      return copy(made);
    },
    spaces_save: ({ doc, baseRevision }) => {
      const next = copy(doc as SpaceDocument);
      const stored = find(next.id);
      const current = stored.doc.revision ?? 0;
      if (current !== baseRevision) {
        throw { ...refuse("conflict", "This Space was changed since it was opened"), current };
      }
      check(next);
      next.revision = current + 1;
      next.meta.createdAt = stored.doc.meta.createdAt;
      next.meta.updatedAt = now();
      stored.doc = next;
      return copy(next);
    },
    spaces_delete: ({ id }) => {
      const stored = find(id);
      spaces.delete(stored.doc.id);
      order.splice(order.indexOf(stored.doc.id), 1);
      trash.set(stored.doc.id, { stored, deletedAt: now() });
    },
    spaces_restore: ({ id }) => {
      const t = typeof id === "string" ? trash.get(id) : undefined;
      if (!t) throw refuse("not_found", "That Space isn't in the trash");
      trash.delete(id as string);
      spaces.set(t.stored.doc.id, t.stored);
      order.unshift(t.stored.doc.id);
    },
    spaces_set_pinned: ({ id, pinned }) => {
      find(id).pinned = pinned === true;
    },
    spaces_mark_opened: ({ id }) => {
      find(id).openedAt = now();
    },
    spaces_export: ({ id, includePrivateNotes }) => {
      const doc = copy(find(id).doc);
      doc.id = crypto.randomUUID();
      doc.revision = 0;
      for (const w of Object.values(doc.widgets)) {
        if (w.kind === "notes" && w.config && w.config.shared !== true && includePrivateNotes !== true) w.config.text = "";
      }
      const a = document.createElement("a");
      a.href = URL.createObjectURL(new Blob([JSON.stringify(doc, null, 2)], { type: "application/json" }));
      a.download = doc.meta.name.replace(/[^a-z0-9 _-]/gi, "_") + ".obdspace";
      a.click();
      setTimeout(() => URL.revokeObjectURL(a.href), 30000);
      return a.download;
    },
    spaces_import: async () => {
      const file = await new Promise<File | undefined>(resolve => {
        const input = document.createElement("input");
        input.type = "file";
        input.accept = ".obdspace";
        input.onchange = () => resolve(input.files?.[0]);
        input.oncancel = () => resolve(undefined);
        input.click();
      });
      if (!file) return null;
      if (file.size > 1048576) throw refuse("invalid", "Space exceeds 1 MB");
      const doc = JSON.parse(await file.text()) as SpaceDocument;
      if (doc.format !== "obdium.space" || doc.formatVersion !== 1 || doc.layout.columns !== 12 ||
          !Array.isArray(doc.layout.items) || !doc.widgets || Object.keys(doc.widgets).length > 200 ||
          !["grey","blue","green","amber","red","violet","teal","pink"].includes(doc.meta.accent ?? "grey")) {
        throw refuse("invalid", "Unsupported Space format");
      }
      const seen = new Set<string>();
      for (const item of doc.layout.items) {
        const w = doc.widgets[item.i];
        if (!/^[a-zA-Z0-9_-]{1,40}$/.test(item.i) || seen.has(item.i) || !Object.hasOwn(doc.widgets, item.i) ||
            ![item.x, item.y, item.w, item.h].every(Number.isInteger) || item.y > 10000 || item.h > 20 ||
            !w || typeof w.kind !== "string" || Object.values(w.bindings ?? {}).some(list => !Array.isArray(list) || list.some(id => typeof id !== "string"))) {
          throw refuse("invalid", "Invalid Space widget");
        }
        seen.add(item.i);
      }
      check(doc);
      const made = commands.spaces_create({ doc }) as SpaceDocument;
      return commands.spaces_load({ id: made.id });
    },
    spaces_editing: () => undefined,
    spaces_erase: ({ ids }) => (ids as string[]).forEach((id) => trash.delete(id)),
    spaces_export_review: ({ id }) => {
      const notes = Object.entries(find(id).doc.widgets).filter(([, w]) => w.kind === "notes" && String(w.config?.text ?? "").trim());
      return {
        privateNotes: notes.filter(([, w]) => w.config?.shared !== true).map(([key]) => key),
        sharedNotes: notes.filter(([, w]) => w.config?.shared === true).map(([key]) => key),
        possibleVins: /\b(?=[A-Z0-9]*[0-9])(?=[A-Z0-9]*[A-Z])[A-HJ-NPR-Z0-9]{17}\b/i.test(JSON.stringify(find(id).doc)) ? ["document"] : [],
      };
    },
  };

  return async function invoke<T>(command: string, args: Record<string, unknown> = {}): Promise<T> {
    await seed();
    // About as long as the app takes to read a small file.
    if (command !== "spaces_import") await new Promise((resolve) => setTimeout(resolve, 15));
    const run = commands[command];
    if (!run) throw refuse("unavailable", "Import and export need the app's file dialogs; the prototype can't open them");
    return run(args) as T;
  };
}
