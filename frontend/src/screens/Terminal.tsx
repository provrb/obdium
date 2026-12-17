import { useLayoutEffect, useRef, useState } from "react";
import { createStore, useStore } from "../lib/store";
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

const PROMPT = "> ";

export function Terminal() {
  const output = useStore(terminal, (s) => s.output);
  const [input, setInput] = useState(PROMPT);
  const outputBox = useRef<HTMLDivElement>(null);

  useLayoutEffect(() => {
    if (outputBox.current) outputBox.current.scrollTop = outputBox.current.scrollHeight;
  }, [output]);

  return (
    <Screen id="terminal">
      <div className="screen-label">TERMINAL</div>
      <div className="connection-details">SEND COMMANDS VIA ELM</div>
      <div className="terminal-output" id="terminal-output" ref={outputBox} style={{ whiteSpace: "pre-line" }}>
        {output}
      </div>
      <input
        type="text"
        className="terminal-input"
        id="terminal-input"
        value={input}
        onChange={(event) => {
          const value = event.target.value;
          setInput(value.startsWith(PROMPT) ? value : PROMPT);
        }}
        onKeyDown={(event) => {
          // The prompt itself can't be edited.
          if (event.currentTarget.selectionStart !== null && event.currentTarget.selectionStart < 2) {
            event.preventDefault();
          }
          if (event.key !== "Enter") return;
          event.preventDefault();
          if (input.trim() === "") return;

          const command = input.slice(2).trim();
          if (command.length > 0) {
            appendTerminalOutput(command);
            emit("terminal-command", command);
            setInput(PROMPT);
          }
        }}
      />
    </Screen>
  );
}
