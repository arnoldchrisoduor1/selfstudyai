import Link from "next/link";
import { useCallback, useEffect, useMemo, useState } from "react";
import { useRouter } from "next/router";

import { Badge } from "@self-study/ui/Badge";
import { Button } from "@self-study/ui/Button";
import { Card } from "@self-study/ui/Card";
import { EmptyState } from "@self-study/ui/EmptyState";
import { ErrorState } from "@self-study/ui/ErrorState";
import { Icon } from "@self-study/ui/Icon";
import { PageHeader } from "@self-study/ui/PageHeader";
import { ProgressBar } from "@self-study/ui/ProgressBar";
import { SectionState } from "@self-study/ui/SectionState";
import { Skeleton } from "@self-study/ui/Skeleton";
import { Tabs, type TabItem } from "@self-study/ui/Tabs";
import { useToast } from "@self-study/ui/useToast";

import { MaterialUploadPanel } from "@/components/MaterialUploadPanel";
import { SubjectSyllabusTree } from "@/components/SubjectSyllabusTree";
import { setActiveSessionId } from "@/lib/active-session";
import {
  getSession,
  getSubject,
  getSubjectProgress,
  getSyllabus,
  listFinishedSessions,
  listOpenSessions,
  listQuestions,
  listSources,
  listTests,
  listTopics,
  listTutorSessions,
  startTutorSession,
  type FinalTest,
  type FinishedQuizRow,
  type Source,
  type Subject,
  type SubjectProgress,
  type Syllabus,
  type SyllabusModule,
  type Topic,
  type TutorSessionSummary,
} from "@/lib/api-client";
import { basePath } from "@/lib/nav";

const TAB_ITEMS: TabItem[] = [
  { id: "syllabus", label: "Syllabus" },
  { id: "materials", label: "Materials" },
  { id: "practice", label: "Practice" },
  { id: "tests", label: "Tests" },
  { id: "stats", label: "Stats" },
];

function formatDate(iso: string | null | undefined): string {
  if (!iso) return "—";
  return new Date(iso).toLocaleDateString("en-US", { month: "short", day: "numeric", year: "numeric" });
}

function formatDuration(seconds: number | null): string {
  if (seconds == null) return "—";
  const minutes = Math.max(1, Math.round(seconds / 60));
  return `${minutes} min`;
}

function topicRowsToModules(topics: Topic[]): SyllabusModule[] {
  const study = topics.filter((topic) => topic.include_in_study !== false);
  return study.map((topic) => ({
    id: topic.id,
    title: topic.title,
    parent_id: topic.parent_id,
    position: topic.position,
    is_core: topic.is_core,
    card_count: 0,
    mastered_count: 0,
    mastery_pct: 0,
    status: "neutral",
    stability_band: "new",
    lapse_count: 0,
  }));
}

function parsedPercent(source: Source): number {
  if (source.status === "ready") return 100;
  if (source.status === "failed") return 0;
  return Math.max(0, Math.min(100, Math.round(source.progress)));
}

export function SubjectWorkspaceSection({ subjectId }: { subjectId: string }) {
  const router = useRouter();
  const { push } = useToast();
  const tabFromQuery = typeof router.query.tab === "string" ? router.query.tab : "syllabus";
  const tab = TAB_ITEMS.some((item) => item.id === tabFromQuery) ? tabFromQuery : "syllabus";

  const [subject, setSubject] = useState<Subject | null>(null);
  const [status, setStatus] = useState<"loading" | "ready" | "error">("loading");
  const [syllabus, setSyllabus] = useState<Syllabus | null>(null);
  const [excludedTopics, setExcludedTopics] = useState<Topic[]>([]);
  const [sources, setSources] = useState<Source[]>([]);
  const [progress, setProgress] = useState<SubjectProgress | null>(null);
  const [bankCountByTopicId, setBankCountByTopicId] = useState<Map<string, number>>(new Map());
  const [finished, setFinished] = useState<FinishedQuizRow[]>([]);
  const [openQuiz, setOpenQuiz] = useState<{ id: string; label: string }[]>([]);
  const [openTutor, setOpenTutor] = useState<TutorSessionSummary[]>([]);
  const [tests, setTests] = useState<FinalTest[]>([]);
  const [fallbackStudyTopics, setFallbackStudyTopics] = useState<Topic[]>([]);
  const [learnBusyId, setLearnBusyId] = useState<string | null>(null);

  const load = useCallback(async () => {
    setStatus("loading");
    try {
      const [subjectRow, sourceRows, progressRow, syllabusResult, questionRows, testRows] = await Promise.all([
        getSubject(subjectId),
        listSources(subjectId),
        getSubjectProgress(subjectId).catch(() => null),
        getSyllabus(subjectId).catch(() => null),
        listQuestions({ subject_id: subjectId, status: "active" }),
        listTests(subjectId),
      ]);

      const topicGroups = await Promise.all(
        sourceRows.map((source) =>
          Promise.all([listTopics(source.id, true), listTopics(source.id, false)] as const),
        ),
      );
      const excluded: Topic[] = [];
      const studyTopics: Topic[] = [];
      for (const [studyOnlyTopics, allTopics] of topicGroups) {
        studyTopics.push(...studyOnlyTopics);
        excluded.push(...allTopics.filter((topic) => topic.include_in_study === false));
      }

      const bank = new Map<string, number>();
      for (const question of questionRows) {
        if (!question.topic_id) continue;
        bank.set(question.topic_id, (bank.get(question.topic_id) ?? 0) + 1);
      }

      const [finishedPage, sessionRows, tutorRows] = await Promise.all([
        listFinishedSessions({ subject_id: subjectId, limit: 50 }),
        listOpenSessions(subjectId).catch(() => []),
        listTutorSessions().catch(() => []),
      ]);

      const openSessions = sessionRows.filter((row) => !row.ended_at);
      const openLabels = await Promise.all(
        openSessions.map(async (row) => {
          try {
            const detail = await getSession(row.id);
            const answered = detail.answered_count ?? 0;
            const total = detail.quiz_length ?? detail.burst_size;
            return { id: row.id, label: `${answered} of ${total} answered` };
          } catch {
            return { id: row.id, label: "In progress" };
          }
        }),
      );

      setSubject(subjectRow);
      setSources(sourceRows);
      setProgress(progressRow);
      setSyllabus(syllabusResult);
      setExcludedTopics(excluded);
      setFallbackStudyTopics(studyTopics);
      setBankCountByTopicId(bank);
      setFinished(finishedPage.items);
      setOpenQuiz(openLabels);
      setOpenTutor(tutorRows.filter((row) => row.subject_id === subjectId && !row.ended_at));
      setTests(testRows);
      setStatus("ready");
    } catch {
      setStatus("error");
    }
  }, [subjectId]);

  useEffect(() => {
    void load();
  }, [load]);

  const syllabusModules = useMemo((): SyllabusModule[] => {
    if (syllabus?.modules.length) return syllabus.modules;
    if (fallbackStudyTopics.length) return topicRowsToModules(fallbackStudyTopics);
    return [];
  }, [syllabus, fallbackStudyTopics]);

  async function setTab(next: string) {
    const query = { ...router.query, id: subjectId, tab: next };
    await router.replace({ pathname: router.pathname, query }, undefined, { shallow: true });
  }

  async function onLearn(topicId: string) {
    setLearnBusyId(topicId);
    try {
      const session = await startTutorSession({ subject_id: subjectId, topic_id: topicId });
      await router.push(`${basePath}/tutor/?id=${encodeURIComponent(session.session_id)}`);
    } catch {
      push("Could not start tutor session", "error");
    } finally {
      setLearnBusyId(null);
    }
  }

  function onQuiz(topicId: string) {
    void router.push(
      `${basePath}/quizzes/?subject_id=${encodeURIComponent(subjectId)}&topic_id=${encodeURIComponent(topicId)}`,
    );
  }

  if (status === "loading" && !subject) {
    return (
      <section className="flex w-full min-w-0 flex-col gap-lg" data-testid="subject-workspace">
        <Skeleton className="h-12 w-full max-w-md" />
        <Skeleton className="h-11 w-full max-w-2xl" />
        <Skeleton className="h-64 w-full rounded-lg" />
      </section>
    );
  }

  if (status === "error" || !subject) {
    return (
      <section data-testid="subject-workspace">
        <ErrorState title="Subject unavailable" message="Could not load this subject." onRetry={() => void load()} />
      </section>
    );
  }

  const coverage =
    syllabus && syllabus.total_topics > 0
      ? Math.round((syllabus.covered_topics / syllabus.total_topics) * 100)
      : progress?.completion_pct;

  return (
    <section className="flex w-full min-w-0 flex-col gap-lg" data-testid="subject-workspace">
      <PageHeader
        title={subject.name}
        description={subject.description || undefined}
        eyebrow={subject.category || "Subject"}
        actions={
          <Button variant="secondary" onClick={() => router.push(`${basePath}/subjects/`)}>
            <Icon name="arrow_back" size="sm" />
            All subjects
          </Button>
        }
      />

      <div className="grid grid-cols-2 gap-sm sm:grid-cols-4">
        <Card className="rounded-lg p-md shadow-sm">
          <p className="text-label-sm uppercase text-text-muted">Materials</p>
          <p className="mt-xs text-headline-sm font-bold">{sources.length}</p>
        </Card>
        <Card className="rounded-lg p-md shadow-sm">
          <p className="text-label-sm uppercase text-text-muted">Syllabus</p>
          <p className="mt-xs text-headline-sm font-bold">
            {syllabus ? `${syllabus.covered_topics} / ${syllabus.total_topics}` : "—"}
          </p>
        </Card>
        <Card className="rounded-lg p-md shadow-sm">
          <p className="text-label-sm uppercase text-text-muted">Coverage</p>
          <p className="mt-xs text-headline-sm font-bold">{coverage != null ? `${Math.round(coverage)}%` : "—"}</p>
        </Card>
        <Card className="rounded-lg p-md shadow-sm">
          <p className="text-label-sm uppercase text-text-muted">Last studied</p>
          <p className="mt-xs text-body-md font-semibold">{formatDate(progress?.last_studied_at)}</p>
        </Card>
      </div>

      <Tabs items={TAB_ITEMS} value={tab} onChange={(id) => void setTab(id)} data-testid="subject-tabs" />

      {tab === "syllabus" ? (
        <SectionState
          status={syllabusModules.length === 0 && excludedTopics.length === 0 ? "empty" : "ready"}
          empty={{
            title: "No syllabus yet",
            message: "Upload materials on the Materials tab to extract topics.",
          }}
        >
          <SubjectSyllabusTree
            studyModules={syllabusModules}
            excludedTopics={excludedTopics}
            bankCountByTopicId={bankCountByTopicId}
            onLearn={(topicId) => void onLearn(topicId)}
            onQuiz={onQuiz}
            learnBusyId={learnBusyId}
          />
        </SectionState>
      ) : null}

      {tab === "materials" ? (
        <div className="flex flex-col gap-lg">
          <MaterialUploadPanel subjectId={subjectId} onUploaded={() => void load()} />
          {sources.length === 0 ? (
            <EmptyState title="No materials" message="Upload a file to start building this subject." />
          ) : (
            <div className="grid grid-cols-1 gap-md md:grid-cols-2">
              {sources.map((source) => (
                <Card key={source.id} className="flex flex-col gap-sm rounded-lg p-md shadow-sm">
                  <div className="flex items-start justify-between gap-sm">
                    <h3 className="min-w-0 flex-1 truncate text-body-md font-bold">{source.title}</h3>
                    <Badge
                      label={source.status === "ready" ? "Ready" : source.status === "failed" ? "Failed" : "Processing"}
                      tone={source.status === "ready" ? "strong" : source.status === "failed" ? "weak" : "review"}
                      className="shrink-0 rounded-md"
                    />
                  </div>
                  <p className="truncate text-label-sm text-text-muted">{source.file_name}</p>
                  {source.status !== "ready" && source.status !== "failed" ? (
                    <ProgressBar value={parsedPercent(source)} label={`${parsedPercent(source)}%`} />
                  ) : null}
                  <Link
                    className="text-label-sm font-semibold text-primary"
                    href={`${basePath}/sources/detail/?id=${source.id}`}
                  >
                    Open reader
                  </Link>
                </Card>
              ))}
            </div>
          )}
          <Button variant="quiet" onClick={() => router.push(`${basePath}/sources/`)}>
            Browse all materials across subjects
          </Button>
        </div>
      ) : null}

      {tab === "practice" ? (
        <div className="flex flex-col gap-lg">
          {openQuiz.length > 0 || openTutor.length > 0 ? (
            <Card className="flex flex-col gap-sm rounded-lg p-md shadow-sm">
              <h2 className="text-headline-sm font-bold">Continue</h2>
              {openQuiz.map((row) => (
                <Button
                  key={row.id}
                  variant="secondary"
                  className="justify-start"
                  onClick={() => {
                    setActiveSessionId(row.id);
                    void router.push(`${basePath}/study/session/?id=${row.id}`);
                  }}
                >
                  Quiz session · {row.label}
                </Button>
              ))}
              {openTutor.map((row) => (
                <Button
                  key={row.id}
                  variant="secondary"
                  className="justify-start"
                  onClick={() => void router.push(`${basePath}/tutor/?id=${encodeURIComponent(row.id)}`)}
                >
                  Tutor · {row.topic_title}
                </Button>
              ))}
            </Card>
          ) : null}
          {finished.length === 0 && openQuiz.length === 0 && openTutor.length === 0 ? (
            <EmptyState title="No practice history" message="Finish a quiz or tutor session to see it here." />
          ) : finished.length > 0 ? (
            <Card className="overflow-hidden rounded-lg shadow-sm">
              <ul className="divide-y divide-border">
                {finished.map((row) => (
                  <li key={row.id} className="flex flex-wrap items-center justify-between gap-sm p-md">
                    <div className="min-w-0">
                      <p className="truncate text-body-md font-medium">{row.concept || "Quiz session"}</p>
                      <p className="text-label-sm text-text-muted">{formatDate(row.ended_at)}</p>
                    </div>
                    {row.score != null ? (
                      <Badge
                        label={`${Math.round(row.score * 100)}%`}
                        tone={row.passed ? "strong" : "review"}
                        className="rounded-md"
                      />
                    ) : (
                      <span className="text-label-sm text-text-muted">{formatDuration(row.duration_s)}</span>
                    )}
                  </li>
                ))}
              </ul>
            </Card>
          ) : null}
        </div>
      ) : null}

      {tab === "tests" ? (
        tests.length === 0 ? (
          <EmptyState
            title="No final tests"
            message="Create a final test from the Assess section."
            action={
              <Button onClick={() => router.push(`${basePath}/tests/`)}>Go to final tests</Button>
            }
          />
        ) : (
          <div className="grid grid-cols-1 gap-md md:grid-cols-2">
            {tests.map((test) => (
              <Card key={test.id} className="flex flex-col gap-sm rounded-lg p-md shadow-sm">
                <h3 className="text-body-md font-bold">{test.title || "Final test"}</h3>
                <p className="text-label-sm text-text-muted capitalize">{test.status.replace(/_/g, " ")}</p>
                {test.score != null ? (
                  <p className="text-body-sm font-semibold">{Math.round(test.score * 100)}% score</p>
                ) : null}
                <Button variant="secondary" onClick={() => router.push(`${basePath}/tests/`)}>
                  Open in tests
                </Button>
              </Card>
            ))}
          </div>
        )
      ) : null}

      {tab === "stats" ? (
        progress ? (
          <div className="grid grid-cols-1 gap-md sm:grid-cols-2">
            <Card className="rounded-lg p-md shadow-sm">
              <p className="text-label-sm uppercase text-text-muted">Completion</p>
              <p className="mt-xs text-headline-md font-bold">{Math.round(progress.completion_pct)}%</p>
              <ProgressBar value={progress.completion_pct} className="mt-sm" />
            </Card>
            <Card className="rounded-lg p-md shadow-sm">
              <p className="text-label-sm uppercase text-text-muted">Mastered topics</p>
              <p className="mt-xs text-headline-md font-bold">{progress.mastered_count}</p>
            </Card>
            <Card className="rounded-lg p-md shadow-sm">
              <p className="text-label-sm uppercase text-text-muted">Review cards</p>
              <p className="mt-xs text-headline-md font-bold">{progress.card_count}</p>
            </Card>
            <Card className="rounded-lg p-md shadow-sm">
              <p className="text-label-sm uppercase text-text-muted">Notes</p>
              <p className="mt-xs text-headline-md font-bold">{progress.note_count}</p>
            </Card>
            {progress.chapter_title ? (
              <Card className="rounded-lg p-md shadow-sm sm:col-span-2">
                <p className="text-label-sm uppercase text-text-muted">Current chapter</p>
                <p className="mt-xs text-body-md font-semibold">{progress.chapter_title}</p>
              </Card>
            ) : null}
          </div>
        ) : (
          <EmptyState title="No stats yet" message="Study this subject to populate progress metrics." />
        )
      ) : null}
    </section>
  );
}