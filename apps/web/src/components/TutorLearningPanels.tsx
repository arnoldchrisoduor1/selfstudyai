import { useEffect, useState } from "react";

import { Badge } from "@self-study/ui/Badge";
import { Card } from "@self-study/ui/Card";

import {
  listLearnedConcepts,
  listShakyConcepts,
  type LearnedConcept,
  type ShakyConcept,
} from "@/lib/api-client";

type Load<T> = { status: "loading" | "ready" | "error"; items: T[] };

export function TutorLearningPanels({
  subjectId,
  topicId,
  refreshKey,
}: {
  subjectId: string;
  topicId?: string;
  refreshKey?: string | number;
}) {
  const [shaky, setShaky] = useState<Load<ShakyConcept>>({ status: "loading", items: [] });
  const [learned, setLearned] = useState<Load<LearnedConcept>>({ status: "loading", items: [] });

  useEffect(() => {
    if (!subjectId) return;
    let live = true;
    const scope = { subject_id: subjectId, topic_id: topicId };
    listShakyConcepts(scope)
      .then((items) => live && setShaky({ status: "ready", items }))
      .catch(() => live && setShaky({ status: "error", items: [] }));
    listLearnedConcepts(scope)
      .then((items) => live && setLearned({ status: "ready", items }))
      .catch(() => live && setLearned({ status: "error", items: [] }));
    return () => {
      live = false;
    };
  }, [subjectId, topicId, refreshKey]);

  return (
    <div className="flex flex-col gap-md" data-testid="tutor-learning-panels">
      <Card className="flex flex-col gap-sm" data-testid="tutor-needs-repetition">
        <h2 className="text-label-md font-semibold uppercase tracking-wide text-text-muted">Needs repetition</h2>
        {shaky.status === "loading" ? (
          <p className="text-body-sm text-text-muted">Loading…</p>
        ) : shaky.status === "error" ? (
          <p className="text-body-sm text-text-muted">Could not load this right now.</p>
        ) : shaky.items.length === 0 ? (
          <p className="text-body-sm text-text-muted">Nothing shaky yet. Concepts you miss will show up here.</p>
        ) : (
          <ul className="flex max-h-56 flex-col gap-xs overflow-y-auto">
            {shaky.items.map((item) => (
              <li key={`${item.concept}-${item.topic_id}`} className="flex flex-col gap-0.5 rounded-md border border-status-review-border bg-status-review-bg/50 px-sm py-xs">
                <span className="text-body-sm font-medium text-foreground">{item.concept}</span>
                <span className="flex flex-wrap items-center gap-xs text-label-sm text-text-muted">
                  {item.topic_title ? <span>{item.topic_title}</span> : null}
                  <Badge label={`${item.misses} ${item.misses === 1 ? "miss" : "misses"}`} tone="review" />
                  <Badge label={item.source === "quiz" ? "Quiz" : "Tutor"} tone="neutral" />
                </span>
              </li>
            ))}
          </ul>
        )}
      </Card>
      <Card className="flex flex-col gap-sm" data-testid="tutor-learned">
        <h2 className="text-label-md font-semibold uppercase tracking-wide text-text-muted">What I&apos;ve learned</h2>
        {learned.status === "loading" ? (
          <p className="text-body-sm text-text-muted">Loading…</p>
        ) : learned.status === "error" ? (
          <p className="text-body-sm text-text-muted">Could not load this right now.</p>
        ) : learned.items.length === 0 ? (
          <p className="text-body-sm text-text-muted">Concepts you answer correctly will be listed here.</p>
        ) : (
          <ul className="flex max-h-56 flex-col gap-xs overflow-y-auto">
            {learned.items.map((item) => (
              <li key={`${item.concept}-${item.topic_id}`} className="flex flex-col gap-0.5 rounded-md border border-status-strong-border bg-status-strong-bg/40 px-sm py-xs">
                <span className="text-body-sm font-medium text-foreground">{item.concept}</span>
                <span className="text-label-sm text-text-muted">
                  {item.topic_title ? `${item.topic_title} · ` : ""}understood {item.understood_count}×
                </span>
              </li>
            ))}
          </ul>
        )}
      </Card>
    </div>
  );
}
