/**
 * The mark of the studio: a picture split by the wipe divider, the
 * processed half on the right. The same shape as the app icon.
 */

interface MarkProps {
  className?: string;
}

export function Mark({ className }: MarkProps) {
  return (
    <svg
      viewBox="0 0 16 16"
      className={className}
      fill="none"
      aria-hidden="true"
      focusable="false"
    >
      <rect
        x="1.25"
        y="3.25"
        width="13.5"
        height="9.5"
        rx="2"
        stroke="currentColor"
        strokeOpacity="0.45"
        strokeWidth="1.5"
      />
      <path d="M7 3.25v9.5" stroke="var(--primary)" strokeWidth="1.5" />
    </svg>
  );
}
