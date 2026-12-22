// The app with the proposed navigation. The screens are the real ones from
// the port; only the shell around them is new: the sidebar replaces the icon
// rail and holds the old header's vehicle identity, and the header's search
// box stays top right.

import { useStore } from "../../src/lib/store";
import { Notifications } from "../../src/components/Notifications";
import { SearchBox } from "../../src/components/Header";
import { Agent } from "../../src/screens/Agent";
import { CarCheck } from "../../src/screens/CarCheck";
import { Connect } from "../../src/screens/Connect";
import { Dashboard } from "../../src/screens/Dashboard";
import { Dtcs } from "../../src/screens/Dtcs";
import { Graphs } from "../../src/screens/Graphs";
import { Pids } from "../../src/screens/Pids";
import { Computers } from "../../src/screens/Computers";
import { MakerReadings } from "../../src/screens/MakerReadings";
import { MonitorTests } from "../../src/screens/MonitorTests";
import { Readiness } from "../../src/screens/Readiness";
import { Settings } from "../../src/screens/Settings";
import { Terminal } from "../../src/screens/Terminal";
import { Vin } from "../../src/screens/Vin";
import { SEARCH_PLACEHOLDERS, ui } from "../../src/state/ui";
import "./agentSpaces";
import { About } from "./About";
import { AlertsPage } from "./AlertsPage";
import { CarsPage } from "./CarsPage";
import "../space/makerSources";
import { library } from "./library";
import { NavSidebar } from "./NavSidebar";
import { LibraryPage, SpacePage } from "./Pages";
import { Palette } from "./Palette";
import { RecordingsPage } from "./RecordingsPage";
import { SessionBar } from "./SessionBar";
import { TitleBar } from "./TitleBar";
import { TrashPage } from "./TrashPage";

/** The old header's search box, top right, on screens that can be searched. */
function SearchSlot() {
  const searchable = useStore(ui, (s) => SEARCH_PLACEHOLDERS[s.screen] !== undefined);
  // Nothing to search on the Spaces welcome page.
  const onLibrary = useStore(ui, (s) => s.screen === "library");
  const noSpaces = useStore(library, (s) => s.spaces.length === 0);
  const trashed = useStore(library, (s) => s.trash.length);
  const emptyTrash = useStore(ui, (s) => s.screen === "trash") && trashed === 0;
  return searchable && !(onLibrary && noSpaces) && !emptyTrash ? (
    <div className="nv-search-slot">
      <SearchBox />
    </div>
  ) : null;
}

export function PrototypeApp() {
  return (
    <>
      <TitleBar />

      <NavSidebar />

      <div className="main nv-main">
        <SearchSlot />
        <Connect />
        <Dashboard />
        <CarCheck />
        <Dtcs />
        <Pids />
        <Readiness />
        <MonitorTests />
        <MakerReadings />
        <Computers />
        <Graphs />
        <Vin />
        <Agent />
        <Terminal />
        <Settings about={<About />} />
        <LibraryPage />
        <TrashPage />
        <RecordingsPage />
        <AlertsPage />
        <CarsPage />
        <SpacePage />
      </div>

      <SessionBar />
      <Palette />
      <Notifications />
    </>
  );
}
