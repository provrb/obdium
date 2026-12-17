import { useStore } from "../lib/store";
import { notifications, removeNotification } from "../state/notifications";

export function Notifications() {
  const items = useStore(notifications, (s) => s.items);

  return (
    <div id="notification-container">
      {items.map((notice) => (
        <div
          key={notice.id}
          className="notification"
          style={notice.removing ? { transition: "opacity 0.2s", opacity: 0 } : undefined}
        >
          <div className="notification-hint">NOTIFICATION</div>
          <button className="notification-close" onClick={() => removeNotification(notice.id)}>
            <svg
              xmlns="http://www.w3.org/2000/svg"
              viewBox="0 0 24 24"
              fill="none"
              stroke="currentColor"
              strokeWidth="2.5"
              strokeLinecap="round"
              strokeLinejoin="round"
            >
              <path d="M18 6 6 18" />
              <path d="m6 6 12 12" />
            </svg>
          </button>
          {/* Text, not HTML: messages can contain adapter output. */}
          <div className="notification-title">{notice.title}</div>
          <div className="notification-desc" title={notice.desc}>
            {notice.desc}
          </div>
          <div className="notification-progress"></div>
        </div>
      ))}
    </div>
  );
}
