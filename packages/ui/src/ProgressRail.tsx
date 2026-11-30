import { cn } from "./cn";
import { ProgressBar } from "./ProgressBar";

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
    <nav aria-label="Outline" data-testid={props["data-testid"] ?? "progress-rail"} className={cn("min-w-0", className)}>
      <div className="md:hidden">
        <ProgressBar value={percent} label={`${position} of ${steps.length}`} />
      </div>
      <ol className="hidden flex-col gap-sm md:flex">
        {steps.map((step, index) => {
          const state = index < current ? "done" : index === current ? "current" : "upcoming";
          return (
            <li key={step.id} className="flex min-h-11 items-center gap-sm">
              <span
                aria-hidden="true"
                className={cn(
                  "h-sm w-sm shrink-0 rounded-full border",
                  state === "current" && "border-primary bg-primary",
                  state === "done" && "border-status-strong bg-status-strong",
                  state === "upcoming" && "border-border bg-surface",
                )}
              />
              <span
                className={cn(
                  "truncate text-body-sm",
                  state === "current" ? "font-semibold text-foreground" : "text-text-muted",
                )}
              >
                <span className="sr-only">{state === "current" ? "Current step. " : ""}</span>
                {step.label}
              </span>
            </li>
          );
        })}
      </ol>
    </nav>
  );
}
