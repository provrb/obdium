// The "⋯" menu on a Space, in the sidebar and on library cards: pin,
// rename, delete. It appears on hover or focus, as in ChatGPT's and
// Claude's chat lists.

import { ExportSpace } from "./Transfer";
import { MoreHorizontal } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { addNotification } from "../../src/state/notifications";
import { deleteSpace, togglePin, type SpaceEntry } from "./library";
import { nav, openPage } from "./nav";

export function SpaceMenu({ space, onRename }: { space: SpaceEntry; onRename: () => void }) {
  const [exporting, setExporting] = useState(false);
  const [open, setOpen] = useState(false);
  // Opens upward when there's no room below (rows near the window's bottom).
  const [up, setUp] = useState(false);
  const root = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!open) return;
    const onDown = (event: PointerEvent) => {
      if (!root.current?.contains(event.target as Node)) setOpen(false);
    };
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") setOpen(false);
    };
    document.addEventListener("pointerdown", onDown);
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("pointerdown", onDown);
      document.removeEventListener("keydown", onKey);
    };
  }, [open]);

  const run = (action: () => void) => () => {
    setOpen(false);
    action();
  };

  const remove = async () => {
    const active = nav.get().openSpace === space.id;
    if (active && (nav.get().dirty || nav.get().saving)) {
      addNotification("Unsaved layout", "Save or cancel your edits before deleting this Space.");
      return;
    }
    if (await deleteSpace(space.id)) {
      if (nav.get().openSpace === space.id) openPage("library");
      addNotification("Space deleted", space.name + " was moved to trash for 30 days.");
    }
  };

  return (
    <div className={"sp-menu" + (open ? " open" : "")} ref={root}>
      <button
        className="sp-menu-button"
        aria-label={`Options for ${space.name}`}
        aria-haspopup="menu"
        aria-expanded={open}
        onClick={(event) => {
          event.stopPropagation();
          const below = window.innerHeight - event.currentTarget.getBoundingClientRect().bottom;
          setUp(below < 162);
          setOpen(!open);
        }}
      >
        <MoreHorizontal size={15} />
      </button>
      {exporting && <ExportSpace space={space} close={() => setExporting(false)} />}
      {open && (
        <div className={"sp-menu-list" + (up ? " up" : "")} role="menu">
          <button role="menuitem" onClick={run(() => togglePin(space.id))}>
            {space.pinned ? "Unpin" : "Pin"}
          </button>
          <button role="menuitem" onClick={run(onRename)}>
            Rename
          </button>
          <button role="menuitem" onClick={run(() => setExporting(true))}>Export…</button>
          <button role="menuitem" className="danger" onClick={run(remove)}>
            Delete
          </button>
        </div>
      )}
    </div>
  );
}

/** The name as a field while renaming. Enter or leaving saves, Escape cancels. */
export function RenameField({ name, onDone, className }: { name: string; onDone: (name: string | null) => void; className?: string }) {
  const [value, setValue] = useState(name);
  const done = useRef(false);
  const finish = (result: string | null) => {
    if (done.current) return;
    done.current = true;
    onDone(result);
  };
  return (
    <input
      className={"sp-rename" + (className ? ` ${className}` : "")}
      autoFocus
      value={value}
      maxLength={80}
      aria-label="Space name"
      onFocus={(event) => event.currentTarget.select()}
      onChange={(event) => setValue(event.target.value)}
      onClick={(event) => event.stopPropagation()}
      onKeyDown={(event) => {
        event.stopPropagation();
        if (event.key === "Enter") finish(value);
        if (event.key === "Escape") finish(null);
      }}
      onBlur={() => finish(value)}
    />
  );
}
