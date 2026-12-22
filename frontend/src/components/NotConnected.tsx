import { goToScreen } from "../state/ui";

export function NotConnected({ children }: { children: string }) {
  return (
    <div className="not-connected">
      <p>{children}</p>
      <button className="btn" onClick={() => goToScreen("connect-settings")}>
        Go to Connection
      </button>
    </div>
  );
}
