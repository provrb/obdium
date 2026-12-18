import type { CSSProperties } from "react";

interface Props {
  label?: string;
  id?: string;
  checked: boolean;
  disabled?: boolean;
  onChange: (checked: boolean) => void;
  className?: string;
  title?: string;
  /** Its name, where the label is drawn apart from the switch. */
  ariaLabel?: string;
  labelStyle?: CSSProperties;
}

/** The app's toggle switch (styles in forms.css). */
export function Switch({ label, id, checked, disabled, onChange, className, title, ariaLabel, labelStyle }: Props) {
  return (
    <label className={className ? `switch ${className}` : "switch"} title={title}>
      {label !== undefined && (
        <label className="settings-label" style={labelStyle ?? { marginLeft: 52 }}>
          {label}
        </label>
      )}
      <input
        type="checkbox"
        id={id}
        aria-label={ariaLabel}
        checked={checked}
        disabled={disabled}
        onChange={(event) => onChange(event.target.checked)}
      />
      <span className="slider"></span>
    </label>
  );
}
