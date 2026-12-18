import { isTauri } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import { ArrowRight, LayoutGrid, Activity, ScanLine, Plug } from "lucide-react";
import { useStore } from "../../src/lib/store";
import { Screen } from "../../src/screens/Screen";
import { ui, showScreen } from "../../src/state/ui";
import { connection } from "../../src/state/connection";
import { settings } from "../../src/state/settings";
import { BUILD_ID } from "./build";
import { createAndOpen, openPage } from "./nav";
import { library } from "./library";

const key = "obdium.welcome." + BUILD_ID;
let automatic = false;
export function firstLaunch() {
  if (ui.get().screen !== "dashboard" || connection.get().connected || settings.get().values.autoConnect) return;
  try {
    if (localStorage.getItem(key)) return;
    localStorage.setItem(key, "seen");
  } catch { return; }
  automatic = isTauri();
  showScreen("welcome");
}

const steps = [
  { title: "Spaces", icon: LayoutGrid, text: "Start with a template or a blank grid. Drag readings into place and save the layout locally, even while disconnected.", screen: "library" },
  { title: "Live data", icon: Activity, text: "Use the plus on a supported reading to add it to a Space. Multiple widgets can share one reading.", screen: "dashboard" },
  { title: "Trouble codes", icon: ScanLine, text: "Review reported codes and freeze frames. A code describes a detected condition and can have multiple causes.", screen: "view-dtcs" },
  { title: "Agent access", icon: Plug, text: "Review the local MCP server and its access settings before connecting an assistant. This tour leaves the server unchanged.", screen: "agent" },
] as const;

export function Welcome() {
  const visible = useStore(ui, s => s.screen === "welcome");
  const online = useStore(connection, s => s.connected);
  useEffect(() => {
    if (!visible) automatic = false;
    if (visible && automatic && online) openPage("dashboard");
  }, [visible, online]);
  return visible ? <Screen id="welcome"><Introduction /></Screen> : null;
}

function Introduction() {
  const [index, setIndex] = useState(-1);
  const hideAi = useStore(settings, s => s.values.hideAi);
  const hasSpaces = useStore(library, s => s.spaces.length > 0);
  const tour = hideAi ? steps.slice(0, 3) : steps;
  const step = tour[index];
  const next = index + 1;
  useEffect(() => {
    const escape = (e: KeyboardEvent) => {
      if (e.key === "Escape" && !e.defaultPrevented && !document.querySelector(".nv-palette")) openPage("dashboard");
    };
    window.addEventListener("keydown", escape);
    return () => window.removeEventListener("keydown", escape);
  }, []);
  return <section className="alt-intro">
    <div className="alt-scene" aria-hidden="true">
      {tour.map(({ title, icon: Icon }, i) => <div key={title} className={index === i ? "current" : ""}>
        <Icon size={18}/>{title}
        {i === 1 && <svg viewBox="0 0 150 30"><path d="M0 23L22 19 36 24 54 12 65 15 83 5 105 19 130 10 150 12" fill="none" stroke="currentColor" strokeWidth="1.5"/></svg>}
      </div>)}
    </div>
    <div className="alt-copy" aria-live="polite">
      <small>{step ? `Explore Alterra  ·  ${next} / ${tour.length}` : "OBDium Alterra  /  2.0 preview"}</small>
      <h1>{step?.title ?? "Welcome to Alterra"}</h1>
      <p>{step?.text ?? "Same mission. A different era."}</p>
      <footer>
        {step ? <>
          <button className="btn primary" onClick={() => openPage(step.screen)}>Open {step.title}</button>
          <button className="btn" onClick={() => setIndex(index - 1)}>Back</button>
          <button className="btn" onClick={() => next < tour.length ? setIndex(next) : openPage("dashboard")}>{next < tour.length ? "Next" : "Finish"} <ArrowRight size={14}/></button>
        </> : <>
          <button className="btn primary" onClick={() => void createAndOpen()}>{hasSpaces ? "Create a Space" : "Create your first Space"}</button>
          <button className="btn" onClick={() => setIndex(0)}>Explore what’s new</button>
        </>}
        <button className="btn" onClick={() => openPage("dashboard")}>Open dashboard</button>
      </footer>
    </div>
  </section>;
}
