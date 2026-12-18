import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "@fontsource-variable/inter";
import { PrototypeApp as App } from "../prototype/shell/PrototypeApp";
import { loadLibrary } from "../prototype/shell/library";
import { autoConnect } from "./state/connection";
import { applyStartupSettings } from "./state/settings";
import { emit } from "./tauri";

import { firstLaunch } from "../prototype/shell/Welcome";
import "../prototype/styles";

applyStartupSettings();
void loadLibrary();

firstLaunch();
createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <App />
  </StrictMode>,
);

emit("frontend-loaded");
emit("get-serial-ports");
emit("get-connection-status");
autoConnect();
