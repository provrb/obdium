import type { ReactNode } from "react";
import { useStore } from "../lib/store";
import { ui, type ScreenId } from "../state/ui";

/**
 * Every screen stays mounted and is shown or hidden, as before the port, so
 * what a screen holds (graphs, scroll position, a half-filled form) survives
 * switching away from it.
 */
export function Screen({ id, children }: { id: ScreenId; children: ReactNode }) {
  const active = useStore(ui, (s) => s.screen === id);
  return (
    <div id={id} className="screen" style={{ display: active ? "flex" : "none" }}>
      {children}
    </div>
  );
}
