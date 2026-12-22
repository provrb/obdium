// The app's shell: the sidebar, the page and the search box.

import { useStore } from "../../src/lib/store";
import { Notifications } from "../../src/components/Notifications";
import { SearchBox } from "../../src/components/Header";
import { Agent } from "../../src/screens/Agent";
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
import { Home } from "./Home";
import { library } from "./library";
import { NavSidebar } from "./NavSidebar";
import { LibraryPage, SpacePage } from "./Pages";
import { Palette } from "./Palette";
import { RecordingsPage } from "./RecordingsPage";
import { SessionBar } from "./SessionBar";
import { TitleBar } from "./TitleBar";
import { TrashPage } from "./TrashPage";

function SearchSlot() {
  const searchable = useStore(ui, (s) => SEARCH_PLACEHOLDERS[s.screen] !== undefined);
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
        <Home />
        <Connect />
        <Dashboard />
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
