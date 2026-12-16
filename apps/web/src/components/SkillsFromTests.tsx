import { useEffect, useState } from "react";

import { Badge } from "@self-study/ui/Badge";
import { Card } from "@self-study/ui/Card";

import { getTestResults, type FinalTest } from "@/lib/api-client";

export function SkillsFromTests({ tests }: { tests: FinalTest[] }) {
  const [skills, setSkills] = useState<{ title: string; score: number }[]>([]);
  const [status, setStatus] = useState<"idle" | "loading" | "ready">("idle");

  useEffect(() => {
    const passed = tests.filter((test) => test.pass === true).slice(0, 8);
    if (passed.length === 0) {
      setSkills([]);
      setStatus("ready");
      return;
    }
    let live = true;
    setStatus("loading");
    Promise.all(passed.map((test) => getTestResults(test.id).catch(() => null))).then((pages) => {
      if (!live) return;
      const byTitle = new Map<string, number>();
      for (const page of pages) {
        if (!page) continue;
        for (const row of page.topic_breakdown) {
          const title = row.topic_title.trim();
          if (!title) continue;
          const ratio = row.answered > 0 ? row.correct / row.answered : row.average_score;
          if (ratio < 0.7) continue;
          const pct = Math.round(ratio * 100);
          const prev = byTitle.get(title);
          if (prev == null || pct > prev) byTitle.set(title, pct);
        }
      }
      setSkills([...byTitle.entries()].map(([title, score]) => ({ title, score })));
      setStatus("ready");
    });
    return () => {
      live = false;
    };
  }, [tests]);

  return (
    <Card className="flex flex-col gap-sm p-md" data-testid="skills-from-tests">
      <div className="flex flex-wrap items-center justify-between gap-sm">
        <h2 className="font-heading text-headline-sm text-foreground">Skills from final tests</h2>
        <Badge label={status === "loading" ? "Loading" : `${skills.length}`} tone="stable" />
      </div>
      <p className="text-body-sm text-text-muted">
        Topics you scored at least 70% on a passed final test.
      </p>
      {status === "ready" && skills.length === 0 ? (
        <p className="text-body-sm text-text-muted">Pass a final test to record a skill here.</p>
      ) : (
        <ul className="flex list-none flex-wrap gap-xs">
          {skills.map((skill) => (
            <li key={skill.title}>
              <Badge label={`${skill.title} · ${skill.score}%`} tone="strong" />
            </li>
          ))}
        </ul>
      )}
    </Card>
  );
}
