// Entry point of the design prototype (prototype/app.html). Runs the real
// screens in a browser against a mock backend, with the proposed navigation.
// Query parameters, set by the viewer (prototype/index.html):
//   link    not-connected | adapter-only | connected | demo
//   spaces  how many Spaces the generated library holds

import "@fontsource-variable/inter";
import { createMockBridge, type LinkState } from "./mock/bridge";
import { useBridge } from "../src/tauri";

const params = new URLSearchParams(location.search);
const LINKS: LinkState[] = ["not-connected", "adapter-only", "connected", "demo"];
const link = LINKS.find((state) => state === params.get("link")) ?? "connected";
const spaceCount = Math.max(0, Math.min(5000, Number(params.get("spaces") ?? 12) || 0));

// Before anything that listens for backend events is loaded.
useBridge(createMockBridge(link, spaceCount));

const [{ StrictMode, createElement }, { createRoot }, { PrototypeApp }, { applyStartupSettings }, { emit }, { loadLibrary }] =
  await Promise.all([
    import("react"),
    import("react-dom/client"),
    import("./shell/PrototypeApp"),
    import("../src/state/settings"),
    import("../src/tauri"),
    import("./shell/library"),
  ]);

await import("./styles");

await loadLibrary();
applyStartupSettings();

(await import("./shell/Welcome")).firstLaunch();
createRoot(document.getElementById("root")!).render(createElement(StrictMode, null, createElement(PrototypeApp)));

emit("frontend-loaded");
emit("get-serial-ports");
emit("get-connection-status");
emit("get-mcp-status");
emit("get-ai-status");
