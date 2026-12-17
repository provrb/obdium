import type { ReactNode } from "react";
import { useStore } from "../lib/store";
import { agent } from "../state/agent";
import { showScreen, ui, type ScreenId } from "../state/ui";

const svgProps = {
  xmlns: "http://www.w3.org/2000/svg",
  viewBox: "0 0 24 24",
  fill: "none",
  stroke: "currentColor",
  strokeWidth: "1.9",
  strokeLinecap: "round" as const,
  strokeLinejoin: "round" as const,
  className: "sidebar-button-img",
};

function SidebarButton(props: { screen: ScreenId; tooltip: string; id?: string; children: ReactNode }) {
  const active = useStore(ui, (s) => s.screen === props.screen);
  return (
    <button
      className={active ? "sidebar-button active-button" : "sidebar-button"}
      data-tooltip={props.tooltip}
      data-screen={props.screen}
      id={props.id}
      onClick={() => showScreen(props.screen)}
    >
      {props.children}
    </button>
  );
}

export function Sidebar() {
  const agentRunning = useStore(agent, (s) => s.running);

  return (
    <div className="sidebar">
      <SidebarButton screen="connect-settings" tooltip="CONNECT">
        <svg {...svgProps} width="28">
          <circle cx="10" cy="7" r="1" />
          <circle cx="4" cy="20" r="1" />
          <path d="M4.7 19.3 19 5" />
          <path d="m21 3-3 1 2 2Z" />
          <path d="M9.26 7.68 5 12l2 5" />
          <path d="m10 14 5 2 3.5-3.5" />
          <path d="m18 12 1-1 1 1-1 1Z" />
        </svg>
      </SidebarButton>
      <SidebarButton screen="vin" tooltip="VIN DECODING">
        <svg {...svgProps} width="30">
          <path d="M12 20h-1a2 2 0 0 1-2-2 2 2 0 0 1-2 2H6" />
          <path d="M13 8h7a2 2 0 0 1 2 2v4a2 2 0 0 1-2 2h-7" />
          <path d="M5 16H4a2 2 0 0 1-2-2v-4a2 2 0 0 1 2-2h1" />
          <path d="M6 4h1a2 2 0 0 1 2 2 2 2 0 0 1 2-2h1" />
          <path d="M9 6v12" />
        </svg>
      </SidebarButton>
      <SidebarButton screen="dashboard" tooltip="OBD DASHBOARD">
        <svg {...svgProps} width="28">
          <path d="m12 14 4-4" />
          <path d="M3.34 19a10 10 0 1 1 17.32 0" />
        </svg>
      </SidebarButton>
      <SidebarButton screen="view-dtcs" tooltip="TROUBLE CODES">
        <svg {...svgProps} width="30">
          <path d="m21.73 18-8-14a2 2 0 0 0-3.48 0l-8 14A2 2 0 0 0 4 21h16a2 2 0 0 0 1.73-3" />
          <path d="M12 9v4" />
          <path d="M12 17h.01" />
        </svg>
      </SidebarButton>
      <SidebarButton screen="readiness-tests" tooltip="I/M READINESS TESTS">
        <svg {...svgProps} width="30">
          <rect width="8" height="4" x="8" y="2" rx="1" ry="1" />
          <path d="M16 4h2a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2h2" />
          <path d="m9 14 2 2 4-4" />
        </svg>
      </SidebarButton>
      <SidebarButton screen="edit" tooltip="VIEW PIDS">
        <svg {...svgProps} width="28">
          <rect width="18" height="18" x="3" y="3" rx="2" />
          <path d="M21 9H3" />
          <path d="M21 15H3" />
        </svg>
      </SidebarButton>
      <SidebarButton screen="graphs" tooltip="VIEW GRAPHS">
        <svg
          xmlns="http://www.w3.org/2000/svg"
          width="30"
          fill="none"
          viewBox="0 0 24 24"
          strokeWidth="1.9"
          stroke="currentColor"
          className="sidebar-button-img"
        >
          <path
            strokeLinecap="round"
            strokeLinejoin="round"
            d="M7.5 14.25v2.25m3-4.5v4.5m3-6.75v6.75m3-9v9M6 20.25h12A2.25 2.25 0 0 0 20.25 18V6A2.25 2.25 0 0 0 18 3.75H6A2.25 2.25 0 0 0 3.75 6v12A2.25 2.25 0 0 0 6 20.25Z"
          />
        </svg>
      </SidebarButton>
      <div style={{ flex: "1 1 auto" }}></div>
      <SidebarButton screen="agent" tooltip="AGENT (MCP)" id="agent-sidebar-button">
        <svg {...svgProps} width="30">
          <path d="M12 8V4H8" />
          <rect width="16" height="12" x="4" y="8" rx="2" />
          <path d="M2 14h2" />
          <path d="M20 14h2" />
          <path d="M15 13v2" />
          <path d="M9 13v2" />
        </svg>
        <span className={agentRunning ? "agent-badge running" : "agent-badge"} id="agent-badge"></span>
      </SidebarButton>
      <SidebarButton screen="terminal" tooltip="TERMINAL">
        <svg {...svgProps} width="30">
          <rect width="18" height="18" x="3" y="3" rx="2" />
          <path d="m10 8 4 4-4 4" />
        </svg>
      </SidebarButton>
      <SidebarButton screen="settings" tooltip="SETTINGS">
        <svg {...svgProps} width="30">
          <path d="M12.22 2h-.44a2 2 0 0 0-2 2v.18a2 2 0 0 1-1 1.73l-.43.25a2 2 0 0 1-2 0l-.15-.08a2 2 0 0 0-2.73.73l-.22.38a2 2 0 0 0 .73 2.73l.15.1a2 2 0 0 1 1 1.72v.51a2 2 0 0 1-1 1.74l-.15.09a2 2 0 0 0-.73 2.73l.22.38a2 2 0 0 0 2.73.73l.15-.08a2 2 0 0 1 2 0l.43.25a2 2 0 0 1 1 1.73V20a2 2 0 0 0 2 2h.44a2 2 0 0 0 2-2v-.18a2 2 0 0 1 1-1.73l.43-.25a2 2 0 0 1 2 0l.15.08a2 2 0 0 0 2.73-.73l.22-.39a2 2 0 0 0-.73-2.73l-.15-.08a2 2 0 0 1-1-1.74v-.5a2 2 0 0 1 1-1.74l.15-.09a2 2 0 0 0 .73-2.73l-.22-.38a2 2 0 0 0-2.73-.73l-.15.08a2 2 0 0 1-2 0l-.43-.25a2 2 0 0 1-1-1.73V4a2 2 0 0 0-2-2z" />
          <circle cx="12" cy="12" r="3" />
        </svg>
      </SidebarButton>
    </div>
  );
}
