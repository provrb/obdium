// The "⋯" menu on a Space, in the sidebar and on library cards: pin,
// rename, delete. It appears on hover or focus, as in ChatGPT's and
// Claude's chat lists.

import { MoreHorizontal } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { notify } from "../../src/state/notifications";
import { deleteSpace, restoreSpace, togglePin, type SpaceEntry } from "./library";
import { nav, openPage, openSpace } from "./nav";

export function SpaceMenu({ space, onRename }: { space: SpaceEntry; onRename: () => void }) {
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
      const items = [...(root.current?.querySelectorAll<HTMLElement>("[role=menuitem]") ?? [])];
      const at = items.indexOf(document.activeElement as HTMLElement);
      const move: Record<string, number> = { ArrowDown: (at + 1) % items.length, ArrowUp: at <= 0 ? items.length - 1 : at - 1, Home: 0, End: items.length - 1 };
      if (event.key === "Tab") setOpen(false);
      else if (event.key === "Escape") {
        setOpen(false);
        root.current?.querySelector<HTMLElement>(".sp-menu-button")?.focus();
      } else if (event.key in move) {
        event.preventDefault();
        items[move[event.key]]?.focus();
      }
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
      notify({ key: "unsaved", kind: "problem", text: "Save or cancel your layout first.", why: `Then you can delete ${space.name}.` });
      return;
    }
    if (await deleteSpace(space.id)) {
      if (nav.get().openSpace === space.id) openPage("library");
      notify({
        key: `deleted-${space.id}`,
        kind: "done",
        text: `${space.name} was moved to the trash.`,
        action: { label: "Undo", run: () => void restoreSpace(space).then((back) => back && active && openSpace(space.id)) },
      });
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
          setUp(below < 132);
          setOpen(!open);
          // Opened from the keyboard: start on the first choice.
          if (!open && event.detail === 0) requestAnimationFrame(() => root.current?.querySelector<HTMLElement>("[role=menuitem]")?.focus());
        }}
      >
        <MoreHorizontal size={15} />
      </button>
      {open && (
        <div className={"sp-menu-list" + (up ? " up" : "")} role="menu">
          <button role="menuitem" onClick={run(() => togglePin(space.id))}>
            {space.pinned ? "Unpin" : "Pin"}
          </button>
          <button role="menuitem" onClick={run(onRename)}>
            Rename
          </button>
          <button role="menuitem" className="danger" onClick={run(remove)}>
            Delete
          </button>
        </div>
      )}
    </div>
  );
}

/** The name as a field while renaming. Enter or leaving saves, Escape cancels. */
export function RenameField({
  name,
  onDone,
  className,
  label = "Space name",
  placeholder,
}: {
  name: string;
  onDone: (name: string | null) => void;
  className?: string;
  label?: string;
  placeholder?: string;
}) {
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
      aria-label={label}
      placeholder={placeholder}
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
