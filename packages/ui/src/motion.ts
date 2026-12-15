import type { Transition } from "framer-motion";

/** Shared motion tokens so every animated component moves the same way. */
export const motionSpring: Transition = { type: "spring", stiffness: 420, damping: 34, mass: 0.8 };

export const motionFast: Transition = { duration: 0.15, ease: [0.2, 0, 0, 1] };

export const motionBase: Transition = { duration: 0.2, ease: [0.2, 0, 0, 1] };

export const fadeSlideX = {
  initial: { opacity: 0, x: -8 },
  animate: { opacity: 1, x: 0 },
  exit: { opacity: 0, x: -8 },
} as const;
