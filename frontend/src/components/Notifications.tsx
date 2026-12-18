import type { SyntheticEvent } from "react";
import { useStore } from "../lib/store";
import { closeNotice, holdNotice, MAX_SHOWN, notifications, releaseNotice, type ShownNotice } from "../state/notifications";

function Mark({ kind }: { kind: ShownNotice["kind"] }) {
  if (kind === "ongoing") return <span className="notice-busy" aria-hidden="true" />;
  if (kind === "done") return null;
  return (
    <svg className="notice-problem" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" aria-hidden="true">
      <circle cx="12" cy="12" r="9" />
      <path d="M12 7.5v5M12 16.2v.1" />
    </svg>
  );
}

function Item({ notice }: { notice: ShownNotice }) {
  const hold = () => holdNotice(notice.id);
  // Not while the pointer or the focus is still on it.
  const release = (event: SyntheticEvent<HTMLElement>) => {
    if (!event.currentTarget.matches(":hover, :focus-within")) releaseNotice(notice.id);
  };
  const close = () => closeNotice(notice.id);
  return (
    <div
      className={notice.removing ? "notice removing" : "notice"}
      role={notice.kind === "problem" ? "alert" : "status"}
      onPointerEnter={hold}
      onPointerLeave={release}
      onFocus={hold}
      onBlur={release}
    >
      <Mark kind={notice.kind} />
      {/* Text, not HTML: messages can contain adapter output. */}
      <div className="notice-text">
        {notice.text}
        {notice.why && <small>{notice.why}</small>}
      </div>
      {notice.action && (
        <button
          className="notice-action"
          onClick={() => {
            close();
            notice.action?.run();
          }}
        >
          {notice.action.label}
        </button>
      )}
      <button className="notice-close" aria-label="Close" onClick={close}>
        <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" aria-hidden="true">
          <path d="M18 6 6 18M6 6l12 12" />
        </svg>
      </button>
    </div>
  );
}

export function Notifications() {
  const items = useStore(notifications, (s) => s.items);
  const waiting = items.length - MAX_SHOWN;

  return (
    <div id="notification-container" role="region" aria-label="Notifications">
      {items.slice(0, MAX_SHOWN).map((notice) => (
        <Item key={notice.id} notice={notice} />
      ))}
      {waiting > 0 && <div className="notice-more">{waiting} more</div>}
    </div>
  );
}
