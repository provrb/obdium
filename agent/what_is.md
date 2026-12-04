# What Agent Access Is

Agent Access lets an AI agent, such as Claude Code or Cursor, use the vehicle connection you already have open in OBDium. You can then ask it questions about your vehicle in plain words, and it reads the trouble codes and live data to answer.

This feature is optional. OBDium works without it, and you can [hide it completely](#turning-it-off).

## How it works

OBDium runs a small server inside the app using MCP (Model Context Protocol), a standard way for AI agents to use tools. When you switch an agent on, it can ask OBDium for things like trouble codes or sensor values, and OBDium reads them from the vehicle.

The agent never talks to your vehicle directly. Everything goes through OBDium, and every request shows up on the **Agent** panel as it happens.

## What you can do with it

Once an agent is connected, you can ask it things like:

- "Why is my check engine light on?"
- "Is my car ready for an emissions test?"
- "Watch my coolant temperature and fuel trims while I rev the engine and tell me if anything looks off."

The agent decides what to read, reads it through OBDium, and answers using what it found.

## Is it safe?

Agent Access was built so that you stay in control.

- **Read-only by default.** Agents can read from your vehicle but not change anything. Clearing trouble codes and sending raw commands stay locked until you turn on **Let agents change the vehicle**. See [What an Agent Can Do](permissions.md).
- **Your computer only.** The server only accepts connections from your own computer. Nothing on your network or the internet can reach it.
- **You see everything.** Every request an agent makes, and what it got back, is listed under **Activity**.
- **Off until you turn it on.** The server does not run until you start it or switch an agent on.

Keep in mind that the agent itself is a separate product. What it sends to its own AI service is covered by that product's privacy terms, not OBDium's.

## What you need

- OBDium connected to a vehicle, or in [Demo Mode](../connecting/demo_mode.md)
- An AI agent that supports MCP. Claude Code, Claude Desktop, Cursor, VS Code, Codex CLI, and Gemini CLI are set up for you. Any other agent that supports MCP over HTTP works with one extra step.

## Turning it off

To stop agents using your vehicle, switch them off or click **Stop Server** on the **Agent** panel.

To remove the feature entirely, turn on **Hide AI features** in [Preferences](../reference/preferences.md). This hides the Agent panel and stops the server.

## Next steps

- [Connecting an AI Agent](connecting.md)
- [What an Agent Can Do](permissions.md)
