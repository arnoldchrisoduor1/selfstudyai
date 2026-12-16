import { Badge } from "@self-study/ui/Badge";
import { Card } from "@self-study/ui/Card";

import type { QuizInsightsReport, QuizSubjectInsight } from "@/lib/api-client";

function pct(value: number | null): string {
  if (value == null) return "—";
  return `${Math.round(value * 100)}%`;
}

function deltaLabel(points: number | null): string {
  if (points == null) return "Need a few more answers";
  const rounded = Math.round(points);
  if (rounded > 0) return `+${rounded} pts`;
  return `${rounded} pts`;
}

const bandLabel: Record<QuizSubjectInsight["band"], string> = {
  strong: "Strong",
  stable: "Steady",
  review: "Review",
  weak: "Weak",
};

export function QuizInsights({ report }: { report: QuizInsightsReport | null }) {
  const tiles = report
    ? [
        { label: "Hard cards cleared", value: String(report.hard_and_correct), hint: "Correct on cards rated hard by the scheduler" },
        { label: "Slow and right", value: String(report.slow_and_correct), hint: "Took 25s or more and still correct" },
        { label: "Unsure, still right", value: String(report.unsure_and_correct), hint: "Grader confidence under 55% and a full mark" },
        { label: "Marked hard, got it", value: String(report.marked_hard_and_correct), hint: "You or the scale called it hard or again, and the answer was correct" },
        { label: "Comebacks", value: String(report.comebacks), hint: "Missed once, correct on a later try" },
        { label: "Quiz vs test", value: `${pct(report.quiz_accuracy)} / ${pct(report.test_accuracy)}`, hint: "Mean score on quiz answers, then final-test answers" },
      ]
    : [];

  return (
    <Card className="flex min-w-0 flex-col gap-md p-lg" data-testid="quiz-insights">
      <div className="flex flex-col gap-xs">
        <h2 className="font-heading text-headline-sm text-foreground">Quiz read</h2>
        <p className="text-body-sm text-text-muted">
          {report?.headline ?? "Quiz attempt stats load with this page."}
        </p>
      </div>
      {!report || report.answered === 0 ? (
        <p className="text-body-sm text-text-muted">
          Overall accuracy {pct(report?.accuracy ?? null)}. Answer a quiz or a final test and the subject movement shows here.
        </p>
      ) : (
        <>
          <p className="text-label-md text-foreground">
            {report.answered} answers · {pct(report.accuracy)} mean score
          </p>
          <div className="grid grid-cols-1 gap-sm sm:grid-cols-2 lg:grid-cols-3">
            {tiles.map((tile) => (
              <div key={tile.label} className="min-w-0 rounded-md bg-muted/50 p-sm">
                <p className="text-label-sm uppercase tracking-wide text-text-muted">{tile.label}</p>
                <p className="mt-xs font-heading text-headline-sm text-foreground">{tile.value}</p>
                <p className="mt-xs text-body-sm text-text-muted">{tile.hint}</p>
              </div>
            ))}
          </div>
          <div className="flex flex-col gap-sm">
            {report.subjects.map((row) => {
              const width = Math.max(0, Math.min(100, Math.round(row.accuracy * 100)));
              return (
                <div key={row.subject_id || row.name} className="flex min-w-0 flex-col gap-xs">
                  <div className="flex min-w-0 flex-wrap items-center justify-between gap-xs">
                    <p className="min-w-0 truncate text-label-md font-semibold text-foreground">{row.name}</p>
                    <div className="flex flex-wrap items-center gap-xs">
                      <span className="text-body-sm text-text-muted">{deltaLabel(row.delta_pts)}</span>
                      <Badge label={bandLabel[row.band] ?? row.band} tone={row.band} />
                      <span className="text-label-md text-foreground">{pct(row.accuracy)}</span>
                    </div>
                  </div>
                  <div className="h-1.5 overflow-hidden rounded-full bg-muted">
                    <div className="h-full rounded-full bg-primary" style={{ width: `${width}%` }} />
                  </div>
                  <p className="text-body-sm text-text-muted">
                    {row.answered} answers
                    {row.hard_and_correct > 0 ? ` · ${row.hard_and_correct} hard cards cleared` : ""}
                    {row.early_accuracy != null && row.late_accuracy != null
                      ? ` · ${pct(row.early_accuracy)} early to ${pct(row.late_accuracy)} latest`
                      : ""}
                  </p>
                </div>
              );
            })}
          </div>
        </>
      )}
    </Card>
  );
}
