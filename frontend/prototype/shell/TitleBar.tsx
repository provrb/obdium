// The window's own title bar, in place of the system's: the app's name on
// the left, minimize, maximize and close on the right, and everything in
// between drags the window (double-click maximizes it).
//
// macOS keeps its own traffic lights, drawn over the left end of this bar
// (backend/tauri.macos.conf.json), so there the name moves over for them.

import { Logo } from "./Logo";
import { useEffect, useState, type ReactNode } from "react";
import { appWindow } from "../../src/tauri";
import { BUILD, NAME } from "./build";
import { closeWindow } from "./nav";

const isMac = navigator.platform.toLowerCase().includes("mac");

/** The system draws these 10 px wide with a 1 px line, so these do too. */
function Glyph({ children }: { children: ReactNode }) {
  return (
    <svg width="10" height="10" viewBox="0 0 10 10" fill="none" stroke="currentColor" aria-hidden="true">
      {children}
    </svg>
  );
}

function WindowControls() {
  const [maximized, setMaximized] = useState(false);
  useEffect(() => appWindow().onMaximized(setMaximized), []);

  // Out of the tab order, like the system's. Alt F4 and Win + arrows work.
  return (
    <div className="tb-controls">
      <button tabIndex={-1} title="Minimize" aria-label="Minimize" onClick={() => appWindow().minimize()}>
        <Glyph>
          <path d="M0 5.5h10" />
        </Glyph>
      </button>
      <button
        tabIndex={-1}
        title={maximized ? "Restore" : "Maximize"}
        aria-label={maximized ? "Restore" : "Maximize"}
        onClick={() => appWindow().toggleMaximize()}
      >
        <Glyph>
          {maximized ? <path d="M2.5 2.5v-2h7v7h-2M.5 2.5h7v7h-7z" /> : <rect x=".5" y=".5" width="9" height="9" rx="1" />}
        </Glyph>
      </button>
      <button tabIndex={-1} className="tb-close" title="Close" aria-label="Close" onClick={closeWindow}>
        <Glyph>
          <path d="m.5.5 9 9M9.5.5l-9 9" />
        </Glyph>
      </button>
    </div>
  );
}

export function TitleBar() {
  // Dimmed while another window is in front, as system title bars are.
  const [focused, setFocused] = useState(() => document.hasFocus());
  useEffect(() => {
    const on = () => setFocused(true);
    const off = () => setFocused(false);
    window.addEventListener("focus", on);
    window.addEventListener("blur", off);
    return () => {
      window.removeEventListener("focus", on);
      window.removeEventListener("blur", off);
    };
  }, []);

  return (
    <header className={"tb" + (focused ? "" : " idle") + (isMac ? " mac" : "")} data-tauri-drag-region>
      <Logo className="tb-ring" />
      <span className="tb-name" data-tauri-drag-region>
        {NAME}
      </span>
      <span className="tb-build" data-tauri-drag-region>
        v{BUILD.generation}-{BUILD.channel}
      </span>
      {!isMac && <WindowControls />}
    </header>
  );
}
