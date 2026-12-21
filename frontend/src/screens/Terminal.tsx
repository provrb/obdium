import { useLayoutEffect, useRef, useState } from "react";
import { createStore, useStore } from "../lib/store";
import { isConnected } from "../state/connection";
import { emit, listen } from "../tauri";
import { Screen } from "./Screen";

const terminal = createStore({ output: "" });

export function appendTerminalOutput(message: string) {
  const now = new Date();
  const time =
    now.toLocaleTimeString("en-US", { hour12: false }) + ":" + now.getMilliseconds().toString().padStart(3, "0");
  terminal.set(({ output }) => ({ output: `${output}${time} ${message}\n` }));
}

listen<string>("update-command-output", appendTerminalOutput);

const clearTerminal = () => terminal.set({ output: "" });

const PROMPT = "> ";

export function Terminal() {
  const output = useStore(terminal, (s) => s.output);
  const [input, setInput] = useState(PROMPT);
  const outputBox = useRef<HTMLDivElement>(null);
  // Follow new output to the bottom, unless the user turns it off to read
  // something further up while replies keep arriving.
  const [follow, setFollow] = useState(true);

  useLayoutEffect(() => {
    if (follow && outputBox.current) outputBox.current.scrollTop = outputBox.current.scrollHeight;
  }, [output, follow]);

  return (
    <Screen id="terminal">
      <div className="screen-label">Terminal</div>
      <div className="connection-details">Send raw commands to the adapter and the car</div>
      {/* Nothing is checked before a command goes out, so say what that means.
          Same look as the caution on the trouble codes screen. */}
      <p className="dtc-caution terminal-caution" id="terminal-caution">
        Commands go to the car exactly as typed. Some clear trouble codes or change settings in the car's computers.
      </p>
      <div className="button-row terminal-toolbar">
        <button className="btn" id="terminal-clear" disabled={output === ""} onClick={clearTerminal}>
          Clear
        </button>
        <button
          className={follow ? "pid-filter active" : "pid-filter"}
          id="terminal-follow"
          aria-pressed={follow}
          title="Keep the newest output in view"
          onClick={() => setFollow((on) => !on)}
        >
          Auto-scroll {follow ? "on" : "off"}
        </button>
      </div>
      <div className="terminal-output" id="terminal-output" ref={outputBox} style={{ whiteSpace: "pre-line" }}>
        {output}
      </div>
      <input
        type="text"
        className="terminal-input"
        id="terminal-input"
        value={input}
        onChange={(event) => {
          // The prompt stays, whatever was selected and typed over.
          const value = event.target.value;
          setInput(value.startsWith(PROMPT) ? value : PROMPT + value.replace("> ", "").replace(/^>/, ""));
        }}
        onKeyDown={(event) => {
          if (event.key !== "Enter") return;
          event.preventDefault();
          if (input.trim() === "") return;

          const command = input.slice(2).trim();
          if (command.length > 0) {
            appendTerminalOutput(command);
            if (isConnected()) emit("terminal-command", command);
            else appendTerminalOutput("Not sent. Connect an adapter first.");
            setInput(PROMPT);
          }
        }}
      />
    </Screen>
  );
}
