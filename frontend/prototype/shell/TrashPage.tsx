// Deleted Spaces: put one back, or delete it for good. The backend clears
// out anything older than 30 days when OBDium starts.

import { ArrowLeft, RotateCcw, Trash2 } from "lucide-react";
import { useEffect, useState } from "react";
import { scrollFade } from "../../src/lib/scrollFade";
import { useStore } from "../../src/lib/store";
import { Screen } from "../../src/screens/Screen";
import type { TrashEntry } from "../../src/spaces/types";
import { notify } from "../../src/state/notifications";
import { reportMatches, useSearchQuery } from "../../src/state/ui";
import { Dialog } from "./Dialog";
import { eraseSpaces, library, relativeTime, restoreSpace } from "./library";
import { openPage, openSpace } from "./nav";

const DAY = 24 * 3600 * 1000;

function timeLeft(deletedAt: string) {
  const days = Math.max(0, Math.ceil(30 - (Date.now() - Date.parse(deletedAt)) / DAY));
  return days <= 1 ? "Last day" : `${days} days left`;
}

async function restore({ id, name }: TrashEntry) {
  if (!(await restoreSpace({ id }))) return;
  notify({ key: `restored-${id}`, kind: "done", text: `${name} is back in your Spaces.`, action: { label: "View", run: () => openSpace(id) } });
}

/** Asks first, since nothing brings these back. */
function Erase({ spaces, close }: { spaces: TrashEntry[]; close: () => void }) {
  const [busy, setBusy] = useState(false);
  const one = spaces.length === 1;
  return (
    <Dialog title={one ? "Delete this Space for good?" : `Delete ${spaces.length} Spaces for good?`} close={close}>
      <p>{one ? `${spaces[0].name} can't be restored after this.` : "They can't be restored after this."}</p>
      <footer>
        <button className="btn" data-focus onClick={close}>
          Cancel
        </button>
        <button
          className="btn danger"
          disabled={busy}
          onClick={async () => {
            setBusy(true);
            await eraseSpaces(spaces.map((space) => space.id));
            close();
          }}
        >
          Delete for good
        </button>
      </footer>
    </Dialog>
  );
}

export function TrashPage() {
  const trash = useStore(library, (s) => s.trash);
  const q = useSearchQuery("trash");
  const shown = q ? trash.filter((space) => space.name.toUpperCase().includes(q)) : trash;
  useEffect(() => reportMatches("trash", shown.length), [shown.length, q]);
  const [erasing, setErasing] = useState<TrashEntry[] | null>(null);

  return (
    <Screen id="trash">
      {erasing && <Erase spaces={erasing} close={() => setErasing(null)} />}
      <div className="sp-page">
        <div className="sp-head caps">
          <div>
            <h1>Trash</h1>
            <p>Deleted Spaces are kept for 30 days</p>
          </div>
        </div>
        <div className="sp-toolbar">
          <button className="btn" onClick={() => openPage("library")}>
            <ArrowLeft size={14} />
            Spaces
          </button>
          {trash.length > 0 && (
            <button className="btn" onClick={() => setErasing(trash)}>
              <Trash2 size={14} />
              Empty trash
            </button>
          )}
        </div>
        <div className="sp-body fades" ref={scrollFade}>
          {shown.length === 0 ? (
            <div className="sp-note">{q ? "Nothing matches that." : "The trash is empty."}</div>
          ) : (
            <div className="sp-rows">
              {shown.map((space) => (
                <div className="sp-row sp-trash-row" key={space.id}>
                  <span className="sp-row-name">
                    <b title={space.name}>{space.name}</b>
                  </span>
                  <span className="sp-row-meta wide">Deleted {relativeTime(Date.parse(space.deletedAt))}</span>
                  <span className="sp-row-meta">{timeLeft(space.deletedAt)}</span>
                  <button className="btn" aria-label={`Restore ${space.name}`} onClick={() => void restore(space)}>
                    <RotateCcw size={13} />
                    Restore
                  </button>
                  <button className="btn icon" title="Delete for good" aria-label={`Delete ${space.name} for good`} onClick={() => setErasing([space])}>
                    <Trash2 size={14} />
                  </button>
                </div>
              ))}
            </div>
          )}
        </div>
      </div>
    </Screen>
  );
}
