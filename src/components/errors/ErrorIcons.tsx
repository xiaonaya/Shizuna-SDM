import type { ReactNode } from "react";

const paths: Record<string, ReactNode> = {
  DropletBroken: (
    <>
      <path d="M12 3c3.4 4.5 5.6 7.4 5.6 10.2A5.6 5.6 0 0 1 12 19" />
      <path d="M12 3C8.6 7.5 6.4 10.4 6.4 13.2A5.6 5.6 0 0 0 9 18.1" />
      <path d="M14.6 9.4l-2.2 2.8 2.4 1.5-2 2.7" />
      <circle cx="7" cy="20.4" r="1" />
      <circle cx="17.4" cy="20.2" r="1.3" />
    </>
  ),
  VesselOverflow: (
    <>
      <path d="M4.5 11h15l-1.4 8.2H5.9L4.5 11Z" />
      <path d="M4 11c2-1.5 4-1.5 6 0s4 1.5 6 0 3.2-1.3 4 0" />
      <path d="M9 4.8c1.2-.8 2.4-.8 3.6 0M9 7.6c1.2-.8 2.4-.8 3.6 0" opacity=".6" />
      <path d="M18 5.5c.7.9 1.1 1.5 1.1 2.1a1.1 1.1 0 0 1-2.2 0c0-.6.4-1.2 1.1-2.1Z" />
    </>
  ),
  VesselLeak: (
    <>
      <path d="M4.5 11h15l-1.4 8.2H5.9L4.5 11Z" />
      <path d="M4 11c2-1.5 4-1.5 6 0s4 1.5 6 0 3.2-1.3 4 0" opacity=".7" />
      <path d="M11 13.4l1.8 1.9-2.2 1.6 1.4 1.8" />
      <path d="M14 20.2c.4.5.6.9.6 1.2a.7.7 0 0 1-1.3 0c0-.3.2-.7.7-1.2Z" />
    </>
  ),
  LockCurrent: (
    <>
      <rect x="5" y="10" width="14" height="10" rx="3" />
      <path d="M8.5 10V7.5a3.5 3.5 0 0 1 7 0" opacity=".65" />
      <path d="M8 15c1.2-.8 2.3-.8 3.5 0s2.3.8 3.5 0" />
      <circle cx="12" cy="17.4" r="1.1" fill="currentColor" stroke="none" />
    </>
  ),
  WaveTimeout: (
    <>
      <path d="M7 3h10M7 21h10" />
      <path d="M8 3c0 4 8 5.5 8 9s-8 5-8 9M16 3c0 4-8 5.5-8 9s8 5 8 9" opacity=".65" />
      <path d="M4 12h3l1.4-2 2.2 4 1.4-2h8" />
    </>
  ),
  ValveClosed: (
    <>
      <circle cx="12" cy="12" r="7.5" />
      <path d="M6.5 12h11M12 6.5v11" opacity=".55" />
      <path d="M12 8.4c1.5 2 2.4 3.2 2.4 4.3a2.4 2.4 0 0 1-4.8 0c0-1.1.9-2.3 2.4-4.3Z" />
      <path d="M5 19 19 5" />
    </>
  ),
  SignalLost: (
    <>
      <path d="M5 16a10 10 0 0 1 14 0" opacity=".4" />
      <path d="M8 13a6 6 0 0 1 8 0" opacity=".7" />
      <circle cx="12" cy="18.2" r="1.2" fill="currentColor" stroke="none" />
      <path d="M3.5 20.5 20.5 3.5" />
    </>
  ),
  MirrorSplit: (
    <>
      <path d="M12 4v5c0 3-4 3.5-4 6.5V20" />
      <path d="M12 9c0 3 4 3.5 4 6.5V20" />
      <path d="M8 9.5c-1.8.6-3 2-3 3.8V20M16 9.5c1.8.6 3 2 3 3.8V20" opacity=".55" />
      <circle cx="8" cy="20.4" r="1" />
      <circle cx="16" cy="20.4" r="1" />
    </>
  ),
  FingerprintCrack: (
    <>
      <path d="M5.5 10.2a7.5 7.5 0 0 1 13 4.3" />
      <path d="M4.5 14.6c.2-1.8.9-3.4 2-4.6M7.2 18.8c.7-1.2 1-2.5 1-4.1a3.8 3.8 0 0 1 7.5-.7" opacity=".75" />
      <path d="M8.8 20c.4-1.3.6-2.7.6-4.3M12.4 18.6c0-1.8 0-3.2.9-4.1" opacity=".55" />
      <path d="M13.6 8.5l-2.4 3.2 2.6 1.8-2.2 3.1" />
    </>
  ),
  FolderLocked: (
    <>
      <path d="M4 8h6l2 2h8v9a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V8Z" />
      <path d="M4 8V6a2 2 0 0 1 2-2h4l2 2h6a2 2 0 0 1 2 2v2" opacity=".55" />
      <rect x="10" y="13" width="6" height="5" rx="1.5" />
      <path d="M11.5 13v-1.2a1.5 1.5 0 0 1 3 0V13" />
    </>
  ),
  ShieldCrack: (
    <>
      <path d="M12 3.5 19 6v5.2c0 4.6-3 7.6-7 9.3-4-1.7-7-4.7-7-9.3V6l7-2.5Z" />
      <path d="M12 4.2v5.4l-2.4 2.2 3.4 2-2.2 3.2" />
    </>
  ),
  HourglassRipple: (
    <>
      <path d="M8 3h8M8 21h8" />
      <path d="M8.5 3c0 3.5 7 5 7 9s-7 5.5-7 9M15.5 3c0 3.5-7 5-7 9s7 5.5 7 9" opacity=".6" />
      <path d="M3.5 12c1-1.4 2-1.4 3 0M17.5 12c1-1.4 2-1.4 3 0" opacity=".5" />
    </>
  ),
  RangeRipple: (
    <>
      <path d="M8 5H4v5M16 5h4v5M8 19H4v-5M16 19h4v-5" />
      <path d="M8 12c1.4-1.6 2.7-1.6 4 0s2.6 1.6 4 0" />
    </>
  ),
  SignpostBroken: (
    <>
      <path d="M10 3h4v18h-4z" opacity=".4" />
      <path d="M12 21V9" />
      <path d="M6 5h10l2 2.5-2 2.5H6z" />
      <path d="M18 12H8l-2 2.5L8 17h10z" opacity=".7" />
      <path d="M12 16.5l1.5 1.4" />
    </>
  ),
  SingleStream: (
    <>
      <path d="M4 8h8M4 12h8M4 16h8" opacity=".45" />
      <path d="M14 8h2M14 12h2M14 16h2" opacity=".3" />
      <path d="M19 6v12" />
    </>
  ),
  GenericWarning: (
    <>
      <circle cx="12" cy="12" r="8.5" />
      <path d="M12 7.5v5.2" />
      <circle cx="12" cy="16.2" r="1.1" fill="currentColor" stroke="none" />
    </>
  ),
  RippleQuestion: (
    <>
      <ellipse cx="12" cy="19" rx="7" ry="1.8" opacity=".4" />
      <ellipse cx="12" cy="19" rx="4" ry="1" opacity=".25" />
      <path d="M9.5 9.2a2.6 2.6 0 0 1 5.1.6c0 1.6-2.6 2-2.6 3.8" />
      <circle cx="12" cy="16.4" r="1" fill="currentColor" stroke="none" />
    </>
  ),
};

export function ErrorIcon({
  name,
  size = 24,
  className,
}: {
  name: string;
  size?: number;
  className?: string;
}) {
  const content = paths[name] ?? paths.RippleQuestion;
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.6"
      strokeLinecap="round"
      strokeLinejoin="round"
      className={className}
      aria-hidden
    >
      {content}
    </svg>
  );
}
