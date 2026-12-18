// The last group on Preferences: the interface's name, what it is, and the
// exact build to paste into a bug report.

import { useState } from "react";
import { SettingsGroup, SettingsRow } from "../../src/screens/Settings";
import { openInBrowser } from "../../src/tauri";
import { Dialog } from "./Dialog";
import { BUILD, BUILD_ID, BUILD_REPORT, NAME } from "./build";

/** The credit OBDb's licence asks for: who made it, the licence, and that it
 *  was changed. */
function Licences({ close }: { close: () => void }) {
  const link = (url: string) => (
    <a href={url} onClick={(event) => (event.preventDefault(), void openInBrowser(url))}>
      {url.replace("https://", "")}
    </a>
  );
  return (
    <Dialog title="Licences" close={close}>
      <div className="licences">
        <p>OBDium is free software under the GNU General Public License, version 3. {link("https://github.com/provrb/obdium")}</p>
        <p>
          Vehicle signal definitions by the OBDb contributors, {link("https://github.com/OBDb")}, licensed under CC BY-SA 4.0,{" "}
          {link("https://creativecommons.org/licenses/by-sa/4.0/")}. OBDium uses an adapted copy: some readings are left out and the format is changed.
          The adapted copy is under the same licence.
        </p>
      </div>
    </Dialog>
  );
}

export function About() {
  const [label, setLabel] = useState("Copy");
  const [licences, setLicences] = useState(false);
  const copy = async () => {
    try {
      await navigator.clipboard.writeText(BUILD_REPORT);
      setLabel("Copied");
    } catch {
      setLabel("Copy failed");
    }
    setTimeout(() => setLabel("Copy"), 1400);
  };

  return (
    <SettingsGroup title="About">
      <SettingsRow label={NAME} hint={"A preview of the new OBDium. Not yet tested on a real car. Expect bugs."} />
      <SettingsRow label={`Version ${BUILD.version}`} hint={`${BUILD_ID}, ${BUILD.kind}. Include this in bug reports.`}>
        <button type="button" className="agent-small-btn" onClick={copy}>
          {label}
        </button>
      </SettingsRow>
      <SettingsRow label="Licences" hint="OBDium's own, and the data it uses." words="credits obdb attribution open source">
        <button type="button" className="agent-small-btn" onClick={() => setLicences(true)}>
          View
        </button>
      </SettingsRow>
      {licences && <Licences close={() => setLicences(false)} />}
    </SettingsGroup>
  );
}
