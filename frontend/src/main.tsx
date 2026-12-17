import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import { autoConnect } from "./state/connection";
import { applyStartupSettings } from "./state/settings";
import { emit } from "./tauri";

// The stylesheets are the ones the app had before the port, unchanged
// except for where fonts.css finds the font files.
import "./styles/tokens.css";
import "./styles/styles.css";
import "./styles/layout.css";
import "./styles/scrollbar.css";
import "./styles/components/card.css";
import "./styles/components/notification.css";
import "./styles/components/forms.css";
import "./styles/components/pid.css";
import "./styles/components/sidebar.css";
import "./styles/components/vin.css";
import "./styles/components/buttons.css";
import "./styles/components/agent.css";
import "./styles/components/graphs.css";
import "./styles/components/pid-list.css";
import "./styles/components/dtcs.css";
import "./styles/fonts.css";
import "./styles/react-root.css";

applyStartupSettings();

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <App />
  </StrictMode>,
);

emit("frontend-loaded");
emit("get-serial-ports");
emit("get-connection-status");
autoConnect();
