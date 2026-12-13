// Line icons used across the app. Each is decorative (`aria-hidden`): the
// control that holds it carries the accessible name.

interface IconProps {
  size?: number;
}

function Svg({ size = 20, children }: IconProps & { children: React.ReactNode }): JSX.Element {
  return (
    <svg
      viewBox="0 0 24 24"
      width={size}
      height={size}
      fill="none"
      stroke="currentColor"
      strokeWidth="1.7"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
      focusable="false"
    >
      {children}
    </svg>
  );
}

export function ChatIcon(props: IconProps): JSX.Element {
  return (
    <Svg {...props}>
      <path d="M4 5.5h16v10H9l-5 4z" />
    </Svg>
  );
}

export function SlidersIcon(props: IconProps): JSX.Element {
  return (
    <Svg {...props}>
      <path d="M5 7h14M5 12h14M5 17h14" />
      <circle cx="9" cy="7" r="2" fill="var(--icon-fill, var(--color-bg))" />
      <circle cx="15" cy="12" r="2" fill="var(--icon-fill, var(--color-bg))" />
      <circle cx="8" cy="17" r="2" fill="var(--icon-fill, var(--color-bg))" />
    </Svg>
  );
}

export function CodeIcon(props: IconProps): JSX.Element {
  return (
    <Svg {...props}>
      <path d="M7 8l-4 4 4 4M17 8l4 4-4 4M14 5l-4 14" />
    </Svg>
  );
}

export function LightbulbIcon(props: IconProps): JSX.Element {
  return (
    <Svg {...props}>
      <path d="M9 18h6M10 21h4M12 3a6 6 0 0 0-3.5 10.9c.6.5 1 1.2 1 2.1h5c0-.9.4-1.6 1-2.1A6 6 0 0 0 12 3z" />
    </Svg>
  );
}

export function PlusIcon(props: IconProps): JSX.Element {
  return (
    <Svg {...props}>
      <path d="M12 5v14M5 12h14" />
    </Svg>
  );
}

export function CopyIcon(props: IconProps): JSX.Element {
  return (
    <Svg {...props}>
      <rect x="8" y="8" width="11" height="12" rx="1.5" />
      <path d="M5 15V5.5A1.5 1.5 0 0 1 6.5 4H15" />
    </Svg>
  );
}

/** An up arrow: send the message. */
export function SendIcon(props: IconProps): JSX.Element {
  return (
    <Svg {...props}>
      <path d="M12 19V5M6 11l6-6 6 6" strokeWidth="2" />
    </Svg>
  );
}

/** A filled square: stop the reply. */
export function StopIcon(props: IconProps): JSX.Element {
  return (
    <Svg {...props}>
      <rect x="7" y="7" width="10" height="10" rx="1.5" fill="currentColor" stroke="none" />
    </Svg>
  );
}

/** Two waves: the Catalysta mark in the rail. */
export function WaveMark(): JSX.Element {
  return (
    <svg viewBox="0 0 26 14" width="26" height="14" aria-hidden="true" focusable="false">
      <path
        d="M1 5c3-3 5-3 8 0s5 3 8 0 5-3 8 0M1 11c3-3 5-3 8 0s5 3 8 0 5-3 8 0"
        fill="none"
        stroke="currentColor"
        strokeWidth="2"
        strokeLinecap="round"
      />
    </svg>
  );
}
