import type { CSSProperties } from "react";

interface Props {
  label?: string;
  id?: string;
  checked: boolean;
  disabled?: boolean;
  onChange: (checked: boolean) => void;
  className?: string;
  title?: string;
  labelStyle?: CSSProperties;
}

/** The app's toggle switch (styles in forms.css). */
export function Switch({ label, id, checked, disabled, onChange, className, title, labelStyle }: Props) {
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
        checked={checked}
        disabled={disabled}
        onChange={(event) => onChange(event.target.checked)}
      />
      <span className="slider"></span>
    </label>
  );
}
