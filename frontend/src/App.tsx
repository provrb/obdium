import { Header } from "./components/Header";
import { Notifications } from "./components/Notifications";
import { Sidebar } from "./components/Sidebar";
import { useStore } from "./lib/store";
import { Agent } from "./screens/Agent";
import { Connect } from "./screens/Connect";
import { Dashboard } from "./screens/Dashboard";
import { Dtcs } from "./screens/Dtcs";
import { Graphs } from "./screens/Graphs";
import { Pids } from "./screens/Pids";
import { Readiness } from "./screens/Readiness";
import { Settings } from "./screens/Settings";
import { Terminal } from "./screens/Terminal";
import { Vin } from "./screens/Vin";
import { connection } from "./state/connection";

export function App() {
  const demo = useStore(connection, (s) => s.demo);

  return (
    <>
      <div className="demo-status" id="demo-status" style={{ display: demo ? "flex" : "none" }}>
        <label>DEMO MODE ACTIVE | READING FAKE DATA</label>
      </div>

      <Sidebar />

      <div className="main">
        <Header />
        <Connect />
        <Dashboard />
        <Dtcs />
        <Pids />
        <Readiness />
        <Graphs />
        <Vin />
        <Agent />
        <Terminal />
        <Settings />
      </div>

      <Notifications />
    </>
  );
}
