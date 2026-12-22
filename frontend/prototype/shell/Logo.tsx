import { useStore } from "../../src/lib/store";
import { findTheme } from "../../src/lib/themes";
import { settings } from "../../src/state/settings";
import ring from "./ring.png";

/** The ring is white, so a light theme shows it on its own dark tile, as the app icon does. */
export function Logo({ className = "" }: { className?: string }) {
  const light = useStore(settings, (s) => findTheme(s.values.theme).light);
  return (
    <span className={`logo ${className}${light ? " tile" : ""}`}>
      <img src={ring} alt="" draggable={false} />
    </span>
  );
}
