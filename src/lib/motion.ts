import type { Transition, Variants } from "framer-motion";

/** Material 3 Expressive spring set. Never inline a spring. */
export const springs = {
  bouncy: { type: "spring", stiffness: 420, damping: 16, mass: 0.8 },
  snappy: { type: "spring", stiffness: 520, damping: 22 },
  gentle: { type: "spring", stiffness: 210, damping: 24 },
  progress: { type: "spring", stiffness: 150, damping: 30, mass: 0.9 },
  dialog: { type: "spring", stiffness: 360, damping: 28, mass: 0.9 },
} as const satisfies Record<string, Transition>;

export const cardVariants: Variants = {
  initial: { opacity: 0, y: 28, scale: 0.97 },
  animate: { opacity: 1, y: 0, scale: 1, transition: springs.bouncy },
  exit: { opacity: 0, scale: 0.95, transition: springs.snappy },
};

export const dialogVariants: Variants = {
  initial: { opacity: 0, scale: 0.94, y: 18 },
  animate: { opacity: 1, scale: 1, y: 0, transition: springs.dialog },
  exit: { opacity: 0, scale: 0.96, y: 10, transition: springs.snappy },
};

export const scrimVariants: Variants = {
  initial: { opacity: 0 },
  animate: { opacity: 1, transition: { duration: 0.18 } },
  exit: { opacity: 0, transition: { duration: 0.14 } },
};

export const popVariants: Variants = {
  initial: { opacity: 0, y: -6, scale: 0.96 },
  animate: { opacity: 1, y: 0, scale: 1, transition: springs.snappy },
  exit: { opacity: 0, y: -4, scale: 0.97, transition: springs.snappy },
};

export const pressable = {
  whileHover: { scale: 1.02 },
  whileTap: { scale: 0.96 },
  transition: springs.snappy,
};

/** Shared layout transition for the rail pill and filter indicator. */
export const layoutSpring: Transition = {
  type: "spring",
  stiffness: 430,
  damping: 34,
  mass: 0.7,
};
