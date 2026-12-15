import { cn } from "./cn";
import { Icon } from "./Icon";

export interface ScoreBadgeProps {
  score: number;
  verdict: string;
  className?: string;
  "data-testid"?: string;
}

export interface VerdictStyle {
  label: string;
  icon: string;
  /** Solid tone for chips. */
  chip: string;
  /** Soft tone for panels and headers. */
  soft: string;
  text: string;
}

const strong: VerdictStyle = {
  label: "Correct",
  icon: "check_circle",
  chip: "border-status-strong-border bg-status-strong-bg text-status-strong",
  soft: "border-status-strong-border bg-status-strong-bg",
  text: "text-status-strong",
};

const review: VerdictStyle = {
  label: "Partly correct",
  icon: "incomplete_circle",
  chip: "border-status-review-border bg-status-review-bg text-status-review",
  soft: "border-status-review-border bg-status-review-bg",
  text: "text-status-review",
};

const weak: VerdictStyle = {
  label: "Not quite",
  icon: "cancel",
  chip: "border-status-weak-border bg-status-weak-bg text-status-weak",
  soft: "border-status-weak-border bg-status-weak-bg",
  text: "text-status-weak",
};

/** Maps an API verdict (or, failing that, the score) to a readable label and tone. */
export function verdictStyle(verdict: string, score: number): VerdictStyle {
  switch (verdict.toLowerCase()) {
    case "correct":
      return strong;
    case "partial":
    case "partly_correct":
      return review;
    case "incorrect":
      return weak;
    default:
      return score >= 0.7 ? { ...strong, label: verdict } : score >= 0.4 ? { ...review, label: verdict } : { ...weak, label: verdict };
  }
}

export function ScoreBadge({ score, verdict, className, ...props }: ScoreBadgeProps) {
  const style = verdictStyle(verdict, score);
  return (
    <span
      data-testid={props["data-testid"]}
      className={cn(
        "inline-flex min-h-9 items-center gap-xs rounded-full border px-md py-xs text-body-md font-semibold",
        style.chip,
        className,
      )}
    >
      <Icon name={style.icon} size="sm" />
      {style.label} · {Math.round(score * 100)}%
    </span>
  );
}
