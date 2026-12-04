# Connecting an AI Agent

For the agents OBDium knows, connecting is one switch. OBDium starts its server and adds itself to the agent's settings for you.

## Connect an agent

1. Connect to a vehicle, or use [Demo Mode](../connecting/demo_mode.md).
2. Open the **Agent** panel.
3. Flip the switch beside your agent.
4. Restart the agent. Most agents only read their settings when they start.
5. Ask the agent about your vehicle.

The status line shows `SERVER RUNNING ON PORT ...` once the server is up, and every request the agent makes appears under **Activity**.

## Agents set up for you

| Agent | Set up automatically |
| --- | --- |
| Claude Code | Yes |
| Claude Desktop | Yes |
| Cursor | Yes |
| VS Code | Yes |
| Codex CLI | Yes |
| Gemini CLI | Yes |

An agent can only be switched on if it has been run on this computer at least once. If yours is installed but can't be switched on, open it once, then come back.

## Connecting any other agent

Any agent that supports MCP over HTTP can connect.

1. On the **Agent** panel, click **Start Server**.
2. Click **Copy URL**.
3. Add that URL to your agent as an MCP server over HTTP. Where this goes depends on the agent, so check its documentation for adding an MCP server.

The address is normally `http://127.0.0.1:8765/mcp`. If that port is already in use, OBDium picks a free one, so always copy the URL from the panel instead of typing it.

## Try it

Once your agent has restarted, ask it something simple:

- "Use OBDium to check if my car is connected."
- "Read my trouble codes and explain them."

In Claude Code, you can also run `/mcp__obdium__explain_code P0300` to have it explain a code. Its answer appears on OBDium's [Trouble Codes](../trouble_codes/explain.md) screen.

## Disconnecting an agent

Flip its switch off. OBDium removes itself from that agent's settings. Click **Stop Server** to stop the server for every agent.

## If it does not work

- **The agent does not see OBDium.** Restart the agent. If it still does not, check that the server is running and the agent's switch is on.
- **The agent says OBDium is not connected.** The agent can reach OBDium, but OBDium is not connected to a vehicle. Connect first, or use Demo Mode.
- **Nothing appears under Activity.** The agent has not made a request yet. Ask it something that needs the vehicle.
- **The agent can't clear codes or send commands.** That is the default. See [What an Agent Can Do](permissions.md).
- **OBDium is not running.** The server lives inside OBDium, so the agent can only use it while OBDium is open.
