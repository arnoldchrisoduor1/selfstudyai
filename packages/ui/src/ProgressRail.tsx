import { motion } from "framer-motion";

import { Icon } from "./Icon";
import { ProgressBar } from "./ProgressBar";
import { cn } from "./cn";
import { motionSpring } from "./motion";

export interface ProgressRailStep {
  id: string;
  label: string;
}

export interface ProgressRailProps {
  steps: ProgressRailStep[];
  currentIndex: number;
  className?: string;
  "data-testid"?: string;
}

export function ProgressRail({ steps, currentIndex, className, ...props }: ProgressRailProps) {
  const total = Math.max(steps.length, 1);
  const current = Math.min(Math.max(currentIndex, 0), total - 1);
  const position = steps.length === 0 ? 0 : current + 1;
  const percent = steps.length === 0 ? 0 : (position / total) * 100;

  return (
    <nav aria-label="Lesson steps" data-testid={props["data-testid"] ?? "progress-rail"} className={cn("min-w-0", className)}>
      <div className="md:hidden">
        <ProgressBar value={percent} label={`Step ${position} of ${steps.length}`} />
      </div>
      <p className="mb-sm hidden text-label-md font-semibold uppercase tracking-wide text-text-muted md:block">
        Lesson steps · {position}/{steps.length}
      </p>
      <ol className="hidden flex-col md:flex">
        {steps.map((step, index) => {
          const state = index < current ? "done" : index === current ? "current" : "upcoming";
          const last = index === steps.length - 1;
          return (
            <li key={step.id} className="relative flex min-h-11 items-start gap-sm pb-xs" aria-current={state === "current" ? "step" : undefined}>
              {!last ? (
                <span aria-hidden="true" className="absolute bottom-0 left-[0.6875rem] top-6 w-0.5 bg-border">
                  <motion.span
                    className="block w-full bg-status-strong"
                    initial={false}
                    animate={{ height: state === "done" ? "100%" : "0%" }}
                    transition={motionSpring}
                  />
                </span>
              ) : null}
              <motion.span
                aria-hidden="true"
                initial={false}
                animate={{ scale: state === "current" ? 1.1 : 1 }}
                transition={motionSpring}
                className={cn(
                  "relative z-10 mt-0.5 inline-flex h-6 w-6 shrink-0 items-center justify-center rounded-full border-2 text-primary-foreground",
                  state === "current" && "border-primary bg-primary shadow-glow",
                  state === "done" && "border-status-strong bg-status-strong",
                  state === "upcoming" && "border-border bg-surface",
                )}
              >
                {state === "done" ? <Icon name="check" size="sm" className="!text-[0.875rem]" /> : null}
                {state === "current" ? <span className="h-2 w-2 rounded-full bg-primary-foreground" /> : null}
              </motion.span>
              <span
                className={cn(
                  "min-w-0 pt-0.5 text-body-md leading-snug transition-colors duration-fast",
                  state === "current" ? "font-semibold text-foreground" : "text-text-muted",
                )}
              >
                <span className="sr-only">{state === "current" ? "Current step. " : state === "done" ? "Completed. " : ""}</span>
                {step.label}
              </span>
            </li>
          );
        })}
      </ol>
    </nav>
  );
}
