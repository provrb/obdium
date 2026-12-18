// The last group on Preferences: the interface's name, what it is, and the
// exact build to paste into a bug report.

import { useState } from "react";
import { SettingsGroup, SettingsRow } from "../../src/screens/Settings";
import { openPage } from "./nav";
import { BUILD, BUILD_ID, BUILD_REPORT, NAME } from "./build";

export function About() {
  const [label, setLabel] = useState("Copy");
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
      <SettingsRow label={NAME} hint={"The new OBDium. Still a preview and not tested on a real car yet, so expect bugs."} />
      <SettingsRow label="Welcome to Alterra" hint="Replay the introduction and guided tour.">
        <button className="agent-small-btn" onClick={() => openPage("welcome")}>Replay</button>
      </SettingsRow>
      <SettingsRow label={`Version ${BUILD.version}`} hint={`${BUILD_ID}, ${BUILD.kind}. Paste this in if you report a bug.`}>
        <button type="button" className="agent-small-btn" onClick={copy}>
          {label}
        </button>
      </SettingsRow>
    </SettingsGroup>
  );
}
