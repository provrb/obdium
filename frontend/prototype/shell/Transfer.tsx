import { useEffect, useState } from "react";
import { Download, Upload } from "lucide-react";
import * as api from "../../src/spaces/api";
import type { ExportReview } from "../../src/spaces/types";
import { addNotification } from "../../src/state/notifications";
import { Dialog } from "./Dialog";
import { loadLibrary, reportSpacesError, type SpaceEntry } from "./library";
import { openSpace } from "./nav";

export function ImportSpace() {
  const [busy, setBusy] = useState(false);
  async function choose() {
    setBusy(true);
    try {
      const loaded = await api.importSpace();
      if (!loaded) return;
      await loadLibrary();
      openSpace(loaded.doc.id);
      const issue = loaded.report.issues[0];
      if (issue) addNotification("Import warning", issue.message);
    } catch (error) {
      reportSpacesError(error);
    } finally { setBusy(false); }
  }
  return <button className="btn" title="Import an .obdspace file as a new Space" disabled={busy} onClick={choose}>
    <Upload size={14}/> Import
  </button>;
}

export function ExportSpace({ space, close }: { space: SpaceEntry; close: () => void }) {
  const [review, setReview] = useState<ExportReview>();
  useEffect(() => {
    let active = true;
    api.exportReview(space.id).then(result => { if (active) setReview(result); })
      .catch(error => { if (active) reportSpacesError(error); });
    return () => { active = false; };
  }, [space.id]);
  const [include, setInclude] = useState(false);
  const [busy, setBusy] = useState(false);
  async function save() {
    setBusy(true);
    try {
      if (await api.exportSpace(space.id, include)) {
        addNotification("Space exported", space.name);
        close();
      }
    } catch (error) { reportSpacesError(error); }
    finally { setBusy(false); }
  }
  return <Dialog title="Export Space" close={close}>
    <p>{space.name} · Saved layout and widget settings only. Live samples stay here.</p>
    {review && <>
      <p>{review.sharedNotes.length} shared notes included. {review.privateNotes.length} private notes excluded by default.</p>
      {review.possibleVins.length > 0 && <p role="alert">Check for vehicle identifiers before sharing. Possible VINs in {review.possibleVins.join(", ")}.</p>}
      {review.privateNotes.length > 0 && <label><input type="checkbox" checked={include} onChange={e => setInclude(e.target.checked)}/> Include private notes</label>}
    </>}
    <footer><button className="btn" onClick={close}>Cancel</button>
      <button className="btn primary" disabled={!review || busy} onClick={save}><Download size={15}/> Export .obdspace</button>
    </footer>
  </Dialog>;
}
