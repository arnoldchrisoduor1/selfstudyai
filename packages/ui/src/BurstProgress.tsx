import { motion } from "framer-motion";

import { ProgressBar } from "./ProgressBar";
import { cn } from "./cn";
import { motionSpring } from "./motion";

export interface BurstProgressProps {
  current: number;
  total: number;
  /** When set, the headline shows the position in the whole quiz instead of the current question set. */
  overallCurrent?: number;
  overallTotal?: number;
  showStepDots?: boolean;
  className?: string;
  "data-testid"?: string;
}

export function BurstProgress({
  current,
  total,
  overallCurrent,
  overallTotal,
  showStepDots = false,
  className,
  ...props
}: BurstProgressProps) {
  const quizMode = overallTotal != null && overallTotal > 0;
  const headlineTotal = quizMode ? overallTotal : total;
  const headlineCurrent = quizMode ? (overallCurrent ?? current) : current;
  const safeHeadlineTotal = Math.max(headlineTotal, 1);
  const activeStep = Math.min(Math.max(headlineCurrent, 0), safeHeadlineTotal);
  const value = Math.round((activeStep / safeHeadlineTotal) * 100);
  const dotCap = 20;
  const dotTotal = quizMode ? Math.min(safeHeadlineTotal, dotCap) : 0;

  return (
    <div data-testid={props["data-testid"]} className={cn("flex flex-col gap-sm", className)}>
      <div className="flex flex-wrap items-center justify-between gap-sm">
        <p className="text-body-md font-semibold text-foreground">
          {quizMode
            ? `Question ${Math.min(activeStep + 1, safeHeadlineTotal)} of ${safeHeadlineTotal}`
            : `Question ${Math.min(current + 1, Math.max(total, 1))} of ${Math.max(total, 1)}`}
        </p>
      </div>
      {showStepDots && dotTotal > 1 ? (
        <div className="flex flex-wrap gap-xs" aria-hidden>
          {Array.from({ length: dotTotal }, (_, index) => (
            <motion.span
              key={index}
              initial={false}
              animate={{ scale: index === activeStep ? 1.35 : 1 }}
              transition={motionSpring}
              className={cn(
                "h-2 w-2 rounded-full transition-colors duration-slow",
                index <= activeStep ? "bg-primary" : "bg-muted",
                index === activeStep && "ring-2 ring-primary-border",
              )}
            />
          ))}
          {safeHeadlineTotal > dotCap ? (
            <span className="text-label-sm text-text-subtle">+{safeHeadlineTotal - dotCap}</span>
          ) : null}
        </div>
      ) : null}
      <ProgressBar value={value} label={`${value}% complete`} />
    </div>
  );
}
