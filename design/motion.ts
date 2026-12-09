import type { Transition, Variants } from "framer-motion";

/**
 * Shizuna motion language.
 * All interactive motion is spring-based. Linear/default easing is forbidden.
 * These presets are the single source of truth; never inline a spring.
 */
export const springs = {
  bouncy: { type: "spring", stiffness: 400, damping: 15, mass: 0.8 },
  snappy: { type: "spring", stiffness: 500, damping: 20 },
  gentle: { type: "spring", stiffness: 200, damping: 20 },
  wobbly: { type: "spring", stiffness: 300, damping: 10 },
  /** Progress bars: springy but non-overshooting, so values never appear to go backwards. */
  progress: { type: "spring", stiffness: 140, damping: 30, mass: 0.9 },
} as const satisfies Record<string, Transition>;

export const cardVariants: Variants = {
  initial: { opacity: 0, y: 36, scale: 0.96 },
  animate: { opacity: 1, y: 0, scale: 1, transition: springs.bouncy },
  exit: { opacity: 0, scale: 0.93, transition: springs.snappy },
};

export const panelVariants: Variants = {
  closed: { opacity: 0, y: 24, scale: 0.98 },
  open: { opacity: 1, y: 0, scale: 1, transition: springs.gentle },
  exit: { opacity: 0, y: 18, scale: 0.985, transition: springs.snappy },
};

export const iconCrossfade: Variants = {
  initial: { opacity: 0, scale: 0.6, rotate: -12 },
  animate: { opacity: 1, scale: 1, rotate: 0, transition: springs.bouncy },
  exit: { opacity: 0, scale: 0.8, rotate: 8, transition: springs.snappy },
};

export const pressable = {
  whileHover: { scale: 1.02 },
  whileTap: { scale: 0.965 },
  transition: springs.snappy,
};

export const toastMotion = {
  enter: { type: "spring", stiffness: 380, damping: 18, mass: 0.85 },
  exit: { type: "spring", stiffness: 520, damping: 26 },
};

/** For loops gated by useCalm(): reduced-motion users get an immediate end state. */
export const instant: Transition = { duration: 0.001 };

/** Shared layout transition for filter pills / list reflow. */
export const layoutSpring: Transition = {
  type: "spring",
  stiffness: 420,
  damping: 32,
  mass: 0.7,
};

export const filterPillVariants: Variants = {
  idle: { opacity: 0, scale: 0.9 },
  active: { opacity: 1, scale: 1, transition: springs.snappy },
};

export const emptyStateVariants: Variants = {
  initial: { opacity: 0, y: 12 },
  animate: { opacity: 1, y: 0, transition: springs.gentle },
  exit: { opacity: 0, y: 8, transition: springs.snappy },
};
