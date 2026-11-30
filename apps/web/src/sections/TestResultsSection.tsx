import { useEffect, useState } from "react";

import { useToast } from "@self-study/ui/useToast";
import { useRouter } from "next/router";

import { Button } from "@self-study/ui/Button";
import { DataTable } from "@self-study/ui/DataTable";
import { ErrorState } from "@self-study/ui/ErrorState";
import { EventTimeline } from "@self-study/ui/EventTimeline";
import { Loader } from "@self-study/ui/Loader";
import { ProgressRing } from "@self-study/ui/ProgressRing";
import { ScoreBadge } from "@self-study/ui/ScoreBadge";
import { StatCard } from "@self-study/ui/StatCard";

import {
  createCardsFromMistakes,
  downloadTestResultsExport,
  getTestResults,
  listFlags,
  type TestResults,
} from "@/lib/api-client";
import { basePath } from "@/lib/nav";

export interface TestResultsSectionProps {
  testId: string;
}

export function TestResultsSection({ testId }: TestResultsSectionProps) {
  const router = useRouter();
  const { push } = useToast();
  const [results, setResults] = useState<TestResults | null>(null);
  const [status, setStatus] = useState<"loading" | "ready" | "error">("loading");
  const [transcriptOn, setTranscriptOn] = useState(false);
  const [exporting, setExporting] = useState(false);
  const [cardsBusy, setCardsBusy] = useState(false);

  useEffect(() => {
    listFlags()
      .then((body) => setTranscriptOn(body.flags.exam_transcript === true))
      .catch(() => setTranscriptOn(false));
  }, []);

  useEffect(() => {
    getTestResults(testId)
      .then((data) => {
        setResults(data);
        setStatus("ready");
      })
      .catch(() => setStatus("error"));
  }, [testId]);

  if (status === "loading") return <Loader label="Loading results" />;
  if (status === "error") {
    return <ErrorState title="Results unavailable" message="Could not load test results." />;
  }
  if (!results) return null;

  const scorePct = Math.round(results.score * 100);
  const totalPoints = transcriptOn
    ? results.per_question.reduce((sum, row) => sum + (row.points ?? 0), 0)
  : null;

  async function onExport() {
    setExporting(true);
    try {
      await downloadTestResultsExport(testId);
    } catch {
      push("Could not export results", "error");
    } finally {
      setExporting(false);
    }
  }

  async function onCardsFromMistakes() {
    setCardsBusy(true);
    try {
      const body = await createCardsFromMistakes(testId);
      push(
        body.question_ids.length
          ? `Created ${body.question_ids.length} review cards`
          : "No missed criteria to convert",
        body.question_ids.length ? "success" : "info",
      );
    } catch {
      push("Could not create cards", "error");
    } finally {
      setCardsBusy(false);
    }
  }

  const columns = [
    { key: "pos", header: "#", cell: (row: (typeof results.per_question)[number]) => String(row.position) },
    { key: "stem", header: "Question", cell: (row: (typeof results.per_question)[number]) => row.question.stem },
    ...(transcriptOn
      ? [
          {
            key: "points",
            header: "Points",
            cell: (row: (typeof results.per_question)[number]) =>
              row.points_max != null ? `${row.points ?? 0}/${row.points_max}` : "—",
          },
        ]
      : []),
    {
      key: "score",
      header: "Score",
      cell: (row: (typeof results.per_question)[number]) =>
        row.attempt ? `${Math.round(row.attempt.score * 100)}%` : "—",
    },
  ];

  return (
    <section className="flex max-w-4xl flex-col gap-lg" data-testid="test-results">
      <h1 className="font-heading text-3xl font-semibold">Test results</h1>
      <div className="flex flex-wrap items-center gap-lg">
        <ProgressRing value={scorePct} label={`${scorePct}%`} data-testid="test-score-ring" />
        <ScoreBadge
          score={results.score}
          verdict={results.pass ? "correct" : "incorrect"}
          data-testid="test-score-badge"
        />
        <StatCard
          label="Pass"
          value={results.pass ? "Pass" : "Fail"}
          data-testid="test-pass-stat"
        />
        {results.time_taken_s !== null ? (
          <StatCard label="Time" value={`${results.time_taken_s}s`} data-testid="test-time-stat" />
        ) : null}
        {totalPoints != null ? (
          <StatCard label="Points" value={`${totalPoints}/100`} data-testid="test-points-stat" />
        ) : null}
      </div>
      <DataTable
        rows={results.per_question}
        getRowId={(row) => row.question_id}
        columns={columns}
      />
      {transcriptOn
        ? results.per_question.map((row) =>
            row.rubric?.length ? (
              <div key={`rubric-${row.question_id}`} className="rounded-md border border-border p-sm">
                <p className="text-label-sm font-semibold text-foreground">{row.question.stem}</p>
                <ul className="mt-xs flex flex-col gap-xs text-body-sm text-text-muted">
                  {row.rubric.map((criterion) => (
                    <li key={criterion.name}>
                      {criterion.name} · {criterion.satisfied ? "satisfied" : "missing"}
                    </li>
                  ))}
                </ul>
              </div>
            ) : null,
          )
        : null}
      {results.topic_breakdown.length ? (
        <DataTable
          rows={results.topic_breakdown}
          getRowId={(row) => row.topic_id ?? row.topic_title}
          columns={[
            { key: "title", header: "Topic", cell: (row) => row.topic_title },
            { key: "avg", header: "Avg score", cell: (row) => `${Math.round(row.average_score * 100)}%` },
          ]}
        />
      ) : null}
      <div>
        <h2 className="mb-sm font-heading text-xl font-semibold">Integrity timeline</h2>
        <EventTimeline
          events={results.integrity_timeline.map((event) => ({
            id: event.id,
            kind: event.kind,
            at: event.at,
            detail:
              transcriptOn && event.duration_s != null ? `${event.duration_s}s away` : undefined,
          }))}
          data-testid="test-integrity-timeline"
        />
      </div>
      <div className="flex flex-wrap gap-md">
        {transcriptOn ? (
          <>
            <Button variant="secondary" disabled={exporting} onClick={onExport} data-testid="test-export-results">
              Export Report
            </Button>
            <Button variant="secondary" disabled={cardsBusy} onClick={onCardsFromMistakes} data-testid="test-cards-mistakes">
              Create cards from mistakes
            </Button>
          </>
        ) : null}
        <Button variant="secondary" onClick={() => router.push(`${basePath}/tests/`)} data-testid="test-back-history">
          Back to history
        </Button>
        <Button onClick={() => router.push(`${basePath}/tests/new/`)} data-testid="test-new-again">
          New test
        </Button>
      </div>
    </section>
  );
}