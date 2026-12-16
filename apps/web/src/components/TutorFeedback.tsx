import { useMemo } from "react";

import { ContentChunk } from "@self-study/ui/ContentChunk";
import { Icon } from "@self-study/ui/Icon";
import { cn } from "@self-study/ui/cn";

import type { TutorSessionView } from "@/lib/api-client";

const COLORS = ["bg-primary", "bg-status-strong", "bg-status-review", "bg-status-weak", "bg-secondary"];

/** CSS-only confetti; hidden entirely under prefers-reduced-motion. */
export function Confetti({ pieces = 28 }: { pieces?: number }) {
  const items = useMemo(
    () =>
      Array.from({ length: pieces }, (_, i) => ({
        id: i,
        left: (i * 100) / pieces + ((i * 7) % 5),
        delay: (i % 7) * 60,
        x: ((i * 37) % 120) - 60,
        r: 180 + ((i * 53) % 360),
        color: COLORS[i % COLORS.length],
      })),
    [pieces],
  );
  return (
    <div
      aria-hidden="true"
      data-testid="tutor-confetti"
      className="pointer-events-none absolute inset-x-0 top-0 h-56 overflow-hidden motion-reduce:hidden"
    >
      {items.map((piece) => (
        <span
          key={piece.id}
          className={cn("absolute top-0 h-2 w-1.5 rounded-sm", piece.color)}
          style={
            {
              left: `${piece.left}%`,
              animation: `confetti-fall 1600ms ${piece.delay}ms ease-out both`,
              "--confetti-x": `${piece.x}px`,
              "--confetti-r": `${piece.r}deg`,
            } as React.CSSProperties
          }
        />
      ))}
    </div>
  );
}

export function SectionCompleteBanner({ title, mastered }: { title: string; mastered: boolean }) {
  return (
    <div
      role="status"
      data-testid="tutor-section-complete"
      className="relative overflow-hidden rounded-lg border border-status-strong-border bg-status-strong-bg p-md motion-safe:animate-[callout-in_400ms_cubic-bezier(0.16,1,0.3,1)_both]"
    >
      {mastered ? <Confetti /> : null}
      <div className="relative flex items-center gap-md">
        <span className="inline-flex h-12 w-12 items-center justify-center rounded-full bg-status-strong text-primary-foreground motion-safe:animate-[check-pop_600ms_ease-out_both]">
          <Icon name="check" size="lg" />
        </span>
        <div className="min-w-0">
          <p className="font-heading text-headline-sm text-foreground">{mastered ? "Section mastered!" : "Section complete"}</p>
          {title ? <p className="truncate text-body-md text-text-muted">{title}</p> : null}
        </div>
      </div>
    </div>
  );
}

function optionText(feedback: NonNullable<TutorSessionView["feedback"]>): string | null {
  return feedback.correct_option ?? null;
}

export function TutorCheckFeedback({ feedback }: { feedback: NonNullable<TutorSessionView["feedback"]> }) {
  const correct = feedback.correct ?? feedback.score >= 0.7;
  const partial = !correct && feedback.score >= 0.4 && feedback.correct === undefined;
  const wrongAnswer = optionText(feedback);
  return (
    <section
      data-testid="tutor-feedback"
      data-correct={correct ? "true" : "false"}
      className={cn(
        "overflow-hidden rounded-card border bg-surface shadow-sm motion-safe:animate-[callout-in_360ms_cubic-bezier(0.16,1,0.3,1)_both]",
        correct ? "border-status-strong-border" : partial ? "border-status-review-border" : "border-status-weak-border",
      )}
    >
      <header
        className={cn(
          "flex items-center gap-sm border-b px-md py-sm",
          correct
            ? "border-status-strong-border bg-status-strong-bg text-status-strong"
            : partial
              ? "border-status-review-border bg-status-review-bg text-status-review"
              : "border-status-weak-border bg-status-weak-bg text-status-weak",
        )}
      >
        <span className="inline-flex motion-safe:animate-[check-pop_500ms_ease-out_both]">
          <Icon name={correct ? "check_circle" : partial ? "contrast" : "cancel"} size="lg" />
        </span>
        <p className="font-semibold">{correct ? "Correct!" : partial ? "Partly there" : "Not quite"}</p>
        <span className="ml-auto text-label-md font-semibold">{Math.round(feedback.score * 100)}%</span>
      </header>
      <div className="flex flex-col gap-md p-md">
        {!correct && wrongAnswer ? (
          <p className="text-body-md text-foreground" data-testid="tutor-correct-option">
            <span className="font-semibold">Correct answer: </span>
            {wrongAnswer}
          </p>
        ) : null}
        {feedback.explanation ? (
          <div data-testid="tutor-explanation" className="flex flex-col gap-xs">
            <h3 className="flex items-center gap-xs text-label-md font-bold uppercase tracking-wide text-primary">
              <Icon name="lightbulb" size="sm" />
              Why
            </h3>
            <ContentChunk markdown={feedback.explanation} size="md" />
          </div>
        ) : null}
        {feedback.model_answer ? (
          <div className="rounded-md border border-primary-border bg-primary-subtle p-md" data-testid="tutor-model-answer">
            <h3 className="mb-xs flex items-center gap-xs text-label-md font-bold uppercase tracking-wide text-primary">
              <Icon name="workspace_premium" size="sm" />
              Model answer
            </h3>
            <ContentChunk markdown={feedback.model_answer} size="md" />
          </div>
        ) : null}
      </div>
    </section>
  );
}
