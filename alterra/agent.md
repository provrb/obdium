# Agent Access in Alterra

**Agent access** lets an AI agent on your computer read your car through OBDium. It is off until you turn it on. In Alterra, an agent can also work with your [Spaces](spaces.md).

## Connect an agent

1. Open **Agent access**.
2. Turn on the switch beside your agent. OBDium sets it up and starts the server.
3. Restart the agent so it picks up OBDium.

Claude Code, Claude Desktop, Cursor, VS Code, Codex CLI and Gemini CLI can be set up this way. For any other agent, click **Start server**, then **Copy URL**, and add it as an MCP server over HTTP.

The server accepts connections only from your own computer.

## What it can do

A connected agent can always read:

- The connection, and the car's details, including the VIN.
- Trouble codes, readiness tests and live readings.
- Your Spaces, including the text in your notes.

It can also show its explanation of a code on the **Trouble codes** page.

Two switches let it do more. Both are off at first.

| Switch | What it allows |
| --- | --- |
| Let agents edit Spaces | Making, changing, copying, deleting and restoring Spaces |
| Let agents control the car | Clearing trouble codes and sending raw commands |

> [!WARNING]
> **Turn on control of the car only when you need it**
> With it on, an agent can clear your codes or send a command without OBDium asking you first. Turn it off afterwards.

When an agent changes or deletes a Space, a notice offers **Undo**. Deleted Spaces go to the [trash](sharing_spaces.md#the-trash).

## See what it did

Every request appears under **Activity** as it happens. Click one to see what was asked and what came back.

## Before you connect one

What an agent reads goes to whichever AI service it uses. That can include your VIN and your notes. If you do not want that, do not connect one.

To remove this page and AI explanations entirely, turn on **Hide AI features** in [Preferences](preferences.md). That also stops the server.
