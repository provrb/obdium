# Explaining a Code with AI

**Explain** tells you what a trouble code means on your vehicle, whether it is safe to drive, the most likely causes, and what to check first. It is written by an AI service you choose.

This feature is optional. OBDium works fully offline without it, and you can [turn it off completely](#turning-ai-features-off).

## Explain a code

1. [Scan for trouble codes](scanning.md) and open a code.
2. Click **Explain**.
3. The first time, a popup asks which AI to use. Pick one and follow its setup.

The explanation appears as it is written. It is saved for that vehicle, so opening the code again does not ask again, and it is included in [exported reports](scanning.md#exporting-a-report).

## Choosing an AI

You can change this any time under **Preferences → Code Explanations**.

| Option | What you need | Cost |
| --- | --- | --- |
| Claude, OpenAI, or Gemini | An API key from that provider | A few cents per explanation, charged to your account with them |
| Claude Code or Codex | The app installed and signed in on your computer | Uses your existing sign-in |

### Using an API key

Pick the provider, paste your key, and click **Save Key**. **Get a Key** opens the provider's key page in your browser.

Your key is stored in your system's keychain, not in a plain file. Click **Remove** to delete it.

### Using Claude Code or Codex

If you already have one of these apps, OBDium runs it in the background with your existing sign-in. It runs in an empty temporary folder with no access to your files. Claude Code runs with all of its tools switched off, and Codex in its read-only sandbox.

If Claude Code is installed but not signed in, **Sign in and explain** opens its sign-in page in your browser and explains the code once you are done.

## What is sent

OBDium sends the trouble codes and your vehicle's year, make, model, engine, and transmission.

It never sends your VIN.

Nothing is sent until you click **Explain**. The explanation goes directly to the AI service you chose, under that service's own privacy terms.

## How much to trust it

An explanation is a starting point, not a diagnosis. AI can be wrong, and it has not seen your vehicle.

- Check before replacing parts.
- If the AI was not sure about a code, OBDium says so.
- For anything that affects safety, have a qualified mechanic confirm it.

## Explanations from an AI agent

If you use [Agent Access](../agent/what_is.md), a connected agent can explain codes as well, and its answer appears on the same screen.

## Turning AI features off

Turn on **Hide AI features** in [Preferences](../reference/preferences.md). This removes code explanations, their settings, and the Agent panel entirely.
