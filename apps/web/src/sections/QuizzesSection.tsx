import { useEffect, useMemo, useState } from "react";
import { useRouter } from "next/router";

import { Badge } from "@self-study/ui/Badge";
import { Button } from "@self-study/ui/Button";
import { Card } from "@self-study/ui/Card";
import { EmptyState } from "@self-study/ui/EmptyState";
import { ErrorState } from "@self-study/ui/ErrorState";
import { FilterChip } from "@self-study/ui/FilterChip";
import { Icon } from "@self-study/ui/Icon";
import { Input } from "@self-study/ui/Input";
import { CardListSkeleton } from "@self-study/ui/LoadingSkeletons";
import { ProgressBar } from "@self-study/ui/ProgressBar";
import { SegmentedControl } from "@self-study/ui/SegmentedControl";
import { Select } from "@self-study/ui/Select";
import { Slider } from "@self-study/ui/Slider";
import { useToast } from "@self-study/ui/useToast";

import {
  createSession,
  getDueQueue,
  getRetention,
  getSessionRecommendation,
  getSyllabus,
  getUpcomingTest,
  listFinishedSessions,
  listFlags,
  listOpenSessions,
  listQuestions,
  listSources,
  listSubjects,
  listTopics,
  retakeSession,
  type FinishedQuizRow,
  type Question,
  type RetentionReport,
  type SessionRecommendation,
  type Source,
  type StudySession,
  type Subject,
  type Topic,
  type UpcomingTest,
} from "@/lib/api-client";
import { QuizTopicScopePicker } from "@/components/QuizTopicScopePicker";
import { MaterialPicker } from "@/components/MaterialPicker";
import { setActiveSessionId } from "@/lib/active-session";
import { basePath } from "@/lib/nav";

const mixClass = "[&>span]:sr-only [&_button]:min-h-11 [&_button]:px-sm [&_button]:py-1 [&_button]:text-label-sm";

function minutesFor(count: number): number {
  if (count <= 0) return 0;
  return Math.max(1, Math.round(count * 1.2));
}

function formatQuizScore(score: number | null): { label: string; tone: "strong" | "stable" | "review" | "weak" } {
  const pct = Math.round((score ?? 0) * 100);
  if (pct >= 90) return { label: `${pct}% Excellent`, tone: "strong" };
  if (pct >= 80) return { label: `${pct}% Good`, tone: "stable" };
  if (pct >= 70) return { label: `${pct}% Needs Review`, tone: "review" };
  return { label: `${pct}% Needs Attention`, tone: "weak" };
}

function formatDuration(seconds: number | null): string {
  if (seconds == null) return "—";
  const mins = Math.floor(seconds / 60);
  const secs = seconds % 60;
  return `${mins}m ${secs}s`;
}

function formatWhen(value: string | null): string {
  if (!value) return "—";
  return new Date(value).toLocaleString("en-US", {
    month: "short",
    day: "numeric",
    hour: "numeric",
    minute: "2-digit",
  });
}

export function QuizzesSection() {
  const router = useRouter();
  const { push } = useToast();
  const [subjects, setSubjects] = useState<Subject[]>([]);
  const [sources, setSources] = useState<Source[]>([]);
  const [sessions, setSessions] = useState<StudySession[]>([]);
  const [dueBySubject, setDueBySubject] = useState<Record<string, number>>({});
  const [topicsBySubject, setTopicsBySubject] = useState<Record<string, string[]>>({});
  const [goldCount, setGoldCount] = useState<number | null>(null);
  const [subjectId, setSubjectId] = useState("");
  const [sourceIds, setSourceIds] = useState<string[]>([]);
  const [grounding, setGrounding] = useState("notes");
  const [countChoice, setCountChoice] = useState("10");
  const [customCount, setCustomCount] = useState("15");
  const [focus, setFocus] = useState("due");
  const [status, setStatus] = useState<"loading" | "ready" | "error">("loading");
  const [starting, setStarting] = useState(false);
  const [retentionReport, setRetentionReport] = useState<RetentionReport | null>(null);
  const [upcoming, setUpcoming] = useState<UpcomingTest | null>(null);
  const [quizOn, setQuizOn] = useState(false);
  const [mcqKind, setMcqKind] = useState(true);
  const [writtenKind, setWrittenKind] = useState(true);
  const [applicationPct, setApplicationPct] = useState(30);
  const [recommendations, setRecommendations] = useState<Record<string, SessionRecommendation>>({});
  const [finished, setFinished] = useState<FinishedQuizRow[]>([]);
  const [finishedOffset, setFinishedOffset] = useState(0);
  const [finishedHasMore, setFinishedHasMore] = useState(false);
  const [resultFilter, setResultFilter] = useState(0);
  const [finishedCounts, setFinishedCounts] = useState<{ all: number; passed: number; failed: number } | null>(
    null,
  );
  const [scopeTopics, setScopeTopics] = useState<Topic[]>([]);
  const [selectedTopicIds, setSelectedTopicIds] = useState<string[]>([]);
  const [subjectQuestions, setSubjectQuestions] = useState<Question[]>([]);
  const [syllabusMastery, setSyllabusMastery] = useState<Map<string, { card_count: number; mastery_pct: number; status: string }>>(
    () => new Map(),
  );
  const finishedPageSize = 4;

  useEffect(() => {
    Promise.allSettled([listSubjects(), listSources(), getDueQueue(), listQuestions({}), listQuestions({ gold: true })]).then(
      async ([subjectRows, sourceRows, dueRows, questionRows, goldRows]) => {
        if (subjectRows.status === "rejected") {
          setStatus("error");
          return;
        }
        const subjectList = subjectRows.value;
        setSubjects(subjectList);
        if (subjectList[0]) setSubjectId(subjectList[0].id);
        const sourceList = sourceRows.status === "fulfilled" ? sourceRows.value : [];
        setSources(sourceList);
        if (goldRows.status === "fulfilled") setGoldCount(goldRows.value.length);
        const questions = questionRows.status === "fulfilled" ? questionRows.value : [];
        const byQuestion = new Map(questions.map((question) => [question.id, question.subject_id]));
        const dueMap: Record<string, number> = {};
        if (dueRows.status === "fulfilled") {
          for (const item of dueRows.value) {
            const id = byQuestion.get(item.question_id);
            if (!id) continue;
            dueMap[id] = (dueMap[id] ?? 0) + 1;
          }
        }
        setDueBySubject(dueMap);
        const open = await Promise.allSettled(subjectList.map((subject) => listOpenSessions(subject.id)));
        setSessions(open.flatMap((result) => (result.status === "fulfilled" ? result.value : [])));
        const ranked = [...subjectList].sort((a, b) => (dueMap[b.id] ?? 0) - (dueMap[a.id] ?? 0)).slice(0, 3);
        const topicEntries = await Promise.all(
          ranked.map(async (subject) => {
            const source = sourceList.find((row) => row.subject_id === subject.id);
            if (!source) return [subject.id, [] as string[]] as const;
            try {
              const topics = await listTopics(source.id, true);
              return [subject.id, topics.map((topic) => topic.title)] as const;
            } catch {
              return [subject.id, [] as string[]] as const;
            }
          }),
        );
        setTopicsBySubject(Object.fromEntries(topicEntries));
        setStatus("ready");
      },
    );
    getRetention().then(setRetentionReport).catch(() => setRetentionReport(null));
    getUpcomingTest().then(setUpcoming).catch(() => setUpcoming(null));
    listFlags()
      .then((body) => setQuizOn(body.flags.quiz_sessions === true))
      .catch(() => setQuizOn(false));
  }, []);

  useEffect(() => {
    if (!router.isReady || status !== "ready") return;
    const fromSubject = typeof router.query.subject_id === "string" ? router.query.subject_id : "";
    if (fromSubject && subjects.some((row) => row.id === fromSubject)) {
      setSubjectId(fromSubject);
    }
  }, [router.isReady, router.query.subject_id, status, subjects]);

  const names = useMemo(() => new Map(subjects.map((subject) => [subject.id, subject.name])), [subjects]);
  const subjectSources = useMemo(
    () => sources.filter((source) => source.subject_id === subjectId),
    [sources, subjectId],
  );

  useEffect(() => {
    setSourceIds((current) => {
      const allowed = new Set(subjectSources.map((source) => source.id));
      const kept = current.filter((id) => allowed.has(id)).slice(0, 2);
      if (kept.length > 0) {
        if (kept.length === current.length && kept.every((id, index) => id === current[index])) return current;
        return kept;
      }
      return subjectSources[0] ? [subjectSources[0].id] : [];
    });
  }, [subjectSources]);

  useEffect(() => {
    if (!subjectId) {
      setScopeTopics([]);
      setSelectedTopicIds([]);
      setSubjectQuestions([]);
      setSyllabusMastery(new Map());
      return;
    }
    setSelectedTopicIds([]);
    let live = true;
    const scopedSources = subjectSources.filter((source) => sourceIds.includes(source.id));
    Promise.all([
      scopedSources.length
        ? Promise.all(scopedSources.map((source) => listTopics(source.id))).then((groups) => groups.flat())
        : Promise.resolve([] as Topic[]),
      listQuestions({ subject_id: subjectId, status: "active" }),
      getSyllabus(subjectId).catch(() => null),
    ])
      .then(([topics, questions, syllabus]) => {
        if (!live) return;
        setScopeTopics(topics);
        setSubjectQuestions(questions);
        const mastery = new Map<string, { card_count: number; mastery_pct: number; status: string }>();
        syllabus?.modules.forEach((module) => {
          mastery.set(module.id, {
            card_count: module.card_count,
            mastery_pct: module.mastery_pct,
            status: module.status,
          });
        });
        setSyllabusMastery(mastery);
        const known = new Set(topics.map((topic) => topic.id));
        const fromTopics =
          typeof router.query.topic_ids === "string"
            ? router.query.topic_ids
                .split(",")
                .map((id) => id.trim())
                .filter((id) => id && known.has(id))
            : [];
        const fromTopic =
          typeof router.query.topic_id === "string" && known.has(router.query.topic_id)
            ? [router.query.topic_id]
            : [];
        const seeded = fromTopics.length > 0 ? fromTopics : fromTopic;
        if (seeded.length > 0) setSelectedTopicIds(seeded);
      })
      .catch(() => {
        if (live) {
          setScopeTopics([]);
          setSubjectQuestions([]);
          setSyllabusMastery(new Map());
        }
      });
    return () => {
      live = false;
    };
  }, [subjectId, sourceIds, subjectSources, router.query.topic_id, router.query.topic_ids]);

  const bankCountByTopicId = useMemo(() => {
    const counts = new Map<string, number>();
    for (const question of subjectQuestions) {
      if (!question.topic_id) continue;
      counts.set(question.topic_id, (counts.get(question.topic_id) ?? 0) + 1);
    }
    return counts;
  }, [subjectQuestions]);

  const openSession = useMemo(
    () => [...sessions].sort((a, b) => b.started_at.localeCompare(a.started_at))[0] ?? null,
    [sessions],
  );
  const recommended = useMemo(
    () => [...subjects].sort((a, b) => (dueBySubject[b.id] ?? 0) - (dueBySubject[a.id] ?? 0)).slice(0, 3),
    [subjects, dueBySubject],
  );

  useEffect(() => {
    if (!quizOn || !recommended.length) return;
    let live = true;
    Promise.all(
      recommended.map((subject) =>
        getSessionRecommendation(subject.id).then((row) => [subject.id, row] as const),
      ),
    )
      .then((rows) => {
        if (!live) return;
        setRecommendations(Object.fromEntries(rows));
      })
      .catch(() => {
        if (live) setRecommendations({});
      });
    return () => {
      live = false;
    };
  }, [quizOn, recommended]);

  useEffect(() => {
    if (!quizOn) {
      setFinishedCounts(null);
      return;
    }
    let live = true;
    void (async () => {
      const rows: FinishedQuizRow[] = [];
      let offset = 0;
      for (;;) {
        const page = await listFinishedSessions({ limit: 100, offset });
        rows.push(...page.items);
        if (!page.has_more) break;
        offset += page.limit;
      }
      if (!live) return;
      const passed = rows.filter((row) => row.passed).length;
      setFinishedCounts({ all: rows.length, passed, failed: rows.length - passed });
    })().catch(() => {
      if (live) setFinishedCounts({ all: 0, passed: 0, failed: 0 });
    });
    return () => {
      live = false;
    };
  }, [quizOn]);

  useEffect(() => {
    if (!quizOn) return;
    let live = true;
    const pass = resultFilter === 1 ? true : resultFilter === 2 ? false : undefined;
    listFinishedSessions({ pass, limit: finishedPageSize, offset: finishedOffset })
      .then((page) => {
        if (!live) return;
        setFinished(page.items);
        setFinishedHasMore(page.has_more);
      })
      .catch(() => {
        if (!live) setFinished([]);
      });
    return () => {
      live = false;
    };
  }, [quizOn, resultFilter, finishedOffset]);

  const burst = countChoice === "custom" ? Number(customCount) || 10 : Number(countChoice) || 10;
  const estimatedMinutes = minutesFor(burst);
  const scopeSummary = useMemo(() => {
    const topicScope = selectedTopicIds.length
      ? selectedTopicIds
      : scopeTopics.filter((topic) => topic.include_in_study !== false).map((topic) => topic.id);
    let bank = 0;
    for (const id of topicScope) bank += bankCountByTopicId.get(id) ?? 0;
    const topicLabel = selectedTopicIds.length ? selectedTopicIds.length : topicScope.length;
    const mcqCount = mcqKind && writtenKind ? Math.round(burst * 0.6) : mcqKind ? burst : 0;
    const writtenCount = mcqKind && writtenKind ? burst - mcqCount : writtenKind ? burst : 0;
    const shortfall = Math.max(0, burst - bank);
    return { topicLabel, bank, mcqCount, writtenCount, shortfall };
  }, [selectedTopicIds, scopeTopics, bankCountByTopicId, burst, mcqKind, writtenKind]);
  const bannerPercent =
    openSession?.answered_count != null && openSession.quiz_length
      ? Math.round((openSession.answered_count / Math.max(1, openSession.quiz_length)) * 100)
      : null;

  const resultFilters = useMemo(() => {
    const counts = finishedCounts ?? { all: 0, passed: 0, failed: 0 };
    return [
      { label: `All (${counts.all})`, pass: undefined as boolean | undefined },
      { label: `Passed (${counts.passed})`, pass: true as boolean | undefined },
      { label: `Needs retry (${counts.failed})`, pass: false as boolean | undefined },
    ];
  }, [finishedCounts]);

  async function start(next: {
    subjectId: string;
    sourceIds?: string[];
    mode: string;
    burst: number;
    topicIds?: string[];
  }) {
    if (!next.subjectId) return;
    if (quizOn && !mcqKind && !writtenKind) {
      push("Select at least one question type", "warning");
      return;
    }
    setStarting(true);
    try {
      const session = await createSession({
        subject_id: next.subjectId,
        scope: {
          source_ids: next.sourceIds ?? sourceIds,
          topic_ids: next.topicIds ?? selectedTopicIds,
        },
        grounding_mode: grounding,
        burst_size: next.burst,
        mode: next.mode,
        ...(quizOn
          ? {
              kinds: { mcq: mcqKind, written: writtenKind },
              weak_only: focus === "weak",
              application_pct: applicationPct,
              estimated_minutes: minutesFor(next.burst),
            }
          : {}),
      });
      setActiveSessionId(session.id);
      await router.push(`${basePath}/study/session/?id=${session.id}`);
    } catch {
      push("Could not start quiz", "error");
    } finally {
      setStarting(false);
    }
  }

  function resume(id: string) {
    setActiveSessionId(id);
    void router.push(`${basePath}/study/session/?id=${id}`);
  }

  async function retake(sessionId: string) {
    setStarting(true);
    try {
      const session = await retakeSession(sessionId);
      setActiveSessionId(session.id);
      await router.push(`${basePath}/study/session/?id=${session.id}`);
    } catch {
      push("Could not retake quiz", "error");
    } finally {
      setStarting(false);
    }
  }

  if (status === "loading") return <CardListSkeleton label="Loading your quizzes" />;
  if (status === "error") return <ErrorState title="Quizzes unavailable" message="The API did not respond." />;
  if (!subjects.length) return <EmptyState title="No subjects" message="Create a subject before generating a quiz." />;

  return (
    <section className="flex w-full min-w-0 flex-col gap-lg pb-xl" data-testid="quizzes">
      <header className="flex flex-col justify-between gap-md lg:flex-row lg:items-start">
        <div className="flex flex-col gap-xs">
          <h1 className="font-heading text-headline-lg text-foreground">Quizzes</h1>
          <p className="text-body-md text-text-muted">
            Test yourself on the topics you choose. Pick a scope, and we&apos;ll build a quiz from your materials.
          </p>
        </div>
        <div className="grid w-full grid-cols-1 gap-sm sm:grid-cols-2 lg:w-auto">
          <Card className="flex min-w-0 flex-wrap items-center gap-sm p-sm lg:min-w-60">
            <span className="inline-flex h-9 w-9 shrink-0 items-center justify-center rounded-md bg-status-review-bg text-status-review">
              <Icon name="star" size="sm" />
            </span>
            <div>
              <div className="flex items-center gap-sm">
                <span className="font-heading text-headline-sm text-foreground">{goldCount ?? 0}</span>
                {retentionReport ? (
                  <Badge label={`${Math.round(retentionReport.retention * 100)}% retained`} tone="review" />
                ) : null}
              </div>
              <p className="text-label-md text-text-muted">Key questions mastered</p>
            </div>
          </Card>
          <Card className="flex min-w-0 flex-wrap items-center gap-sm p-sm lg:min-w-60">
            <span className="inline-flex h-9 w-9 shrink-0 items-center justify-center rounded-md bg-primary-subtle text-primary">
              <Icon name="analytics" size="sm" />
            </span>
            <div>
              <div className="flex items-center gap-sm">
                <span className="font-heading text-headline-sm text-foreground">
                  {upcoming ? `${upcoming.readiness}%` : "—"}
                </span>
                {upcoming ? <Badge label={upcoming.band} tone="stable" /> : null}
              </div>
              <p className="text-label-sm text-text-muted">
                {upcoming
                  ? `Target ${upcoming.target}% · ${upcoming.readiness_delta >= 0 ? "+" : ""}${upcoming.readiness_delta}`
                  : "Set an exam date in settings to track readiness."}
              </p>
            </div>
          </Card>
        </div>
      </header>

      <Card className="flex flex-col justify-between gap-sm p-md sm:flex-row sm:items-center">
        <div className="flex min-w-0 flex-1 items-center gap-sm">
          <span className="inline-flex h-9 w-9 shrink-0 items-center justify-center rounded-md bg-primary text-primary-foreground">
            <Icon name="play_arrow" size="sm" />
          </span>
          <div className="min-w-0 flex-1">
            <p className="truncate text-label-md font-semibold text-foreground">
              {openSession
                ? openSession.answered_count != null && openSession.quiz_length
                  ? `${names.get(openSession.subject_id) ?? "Subject"} quiz · ${openSession.answered_count} of ${openSession.quiz_length} answered`
                  : `${names.get(openSession.subject_id) ?? "Subject"} quiz · ${openSession.burst_size} questions`
                : "No quiz in progress"}
            </p>
            {openSession ? (
              bannerPercent != null ? (
                <ProgressBar value={bannerPercent} label={`${bannerPercent}% complete`} />
              ) : (
                <p className="text-body-sm text-text-muted">In progress</p>
              )
            ) : (
              <p className="text-body-sm text-text-muted">Create a quiz below to get started.</p>
            )}
          </div>
        </div>
        <Button
          disabled={!openSession || starting}
          className="disabled:opacity-100"
          onClick={() => openSession && resume(openSession.id)}
        >
        {openSession ? "Resume quiz" : "Resume"}
          <Icon name="arrow_forward" size="sm" />
        </Button>
      </Card>

      <Card className="flex flex-col gap-md p-lg">
        <div className="flex items-center gap-sm">
          <span className="inline-flex h-8 w-8 items-center justify-center rounded-md bg-primary text-primary-foreground">
            <Icon name="auto_awesome" size="sm" />
          </span>
          <div>
            <h2 className="font-heading text-body-lg font-semibold text-foreground">Build a quiz</h2>
            <p className="text-label-md text-text-muted">
              Choose what to cover and how many questions you want.
            </p>
          </div>
        </div>
        <div className="grid grid-cols-1 gap-md lg:grid-cols-[minmax(0,1.4fr)_minmax(0,1fr)]">
          <div className="flex flex-col gap-md">
            <div className="flex flex-col gap-md">
              <Select
                label="Subject"
                value={subjectId}
                onChange={(event) => setSubjectId(event.target.value)}
                options={subjects.map((subject) => ({ value: subject.id, label: subject.name }))}
              />
              <div className="flex flex-col gap-xs">
                <p className="text-label-md font-semibold uppercase tracking-wide text-text-muted">1 · Materials</p>
                <MaterialPicker
                  sources={subjectSources.map((source) => ({ id: source.id, title: source.title }))}
                  selectedIds={sourceIds}
                  onChange={setSourceIds}
                />
              </div>
              <p className="text-label-md font-semibold uppercase tracking-wide text-text-muted">2 · Topics</p>
            <SegmentedControl
              label="Questions from"
              value={grounding}
              onChange={setGrounding}
              options={[
                { value: "notes", label: "My materials" },
                { value: "online", label: "Online material" },
              ]}
            />
            <QuizTopicScopePicker
              topics={scopeTopics}
              selectedIds={selectedTopicIds}
              onSelectedIdsChange={setSelectedTopicIds}
              masteryByTopicId={syllabusMastery}
              bankCountByTopicId={bankCountByTopicId}
              data-testid="quiz-topic-scope"
            />
            </div>
          </div>
          <Card className="flex h-fit flex-col gap-sm border-border bg-muted/20 p-md">
            <h3 className="font-heading text-label-md font-semibold uppercase tracking-wide text-text-muted">
              Summary
            </h3>
            <p className="text-body-md text-foreground">
              {scopeSummary.topicLabel} topic{scopeSummary.topicLabel === 1 ? "" : "s"} ·{" "}
              {scopeSummary.bank} question{scopeSummary.bank === 1 ? "" : "s"} in bank
            </p>
            <p className="text-body-sm text-text-muted">
              {burst} questions · ~{estimatedMinutes} min
            </p>
            {quizOn && (mcqKind || writtenKind) ? (
              <p className="text-body-sm text-text-muted">
                {scopeSummary.mcqCount > 0 ? `${scopeSummary.mcqCount} MCQ` : ""}
                {scopeSummary.mcqCount > 0 && scopeSummary.writtenCount > 0 ? " · " : ""}
                {scopeSummary.writtenCount > 0 ? `${scopeSummary.writtenCount} written` : ""}
              </p>
            ) : null}
            {scopeSummary.shortfall > 0 ? (
              <p className="text-body-sm text-status-review">
                Up to {scopeSummary.shortfall} new question
                {scopeSummary.shortfall === 1 ? "" : "s"} may be generated at start.
              </p>
            ) : null}
          </Card>
        </div>
        <div className="grid grid-cols-1 gap-md sm:grid-cols-2 lg:grid-cols-4">
          <div className="flex flex-col gap-xs">
            <span className="text-label-sm uppercase tracking-wide text-text-muted">Number of questions</span>
            <div className="flex flex-wrap gap-xs">
              {["5", "10", "20", "custom"].map((choice) => (
                <Button
                  key={choice}
                  variant="quiet"
                  size="sm"
                  className={countChoice === choice ? "bg-surface text-primary shadow-sm" : ""}
                  onClick={() => setCountChoice(choice)}
                >
                  {choice === "custom" ? "Custom" : choice}
                </Button>
              ))}
            </div>
            {countChoice === "custom" ? (
              <Input
                label="Custom count"
                type="number"
                min={1}
                max={50}
                value={customCount}
                onChange={(event) => setCustomCount(event.target.value)}
              />
            ) : null}
          </div>
          <div className="flex flex-col gap-xs">
            <span className="text-label-sm uppercase tracking-wide text-text-muted">Question types</span>
            <div className="flex flex-wrap gap-xs">
              <Button
                variant="quiet"
                size="sm"
                disabled={!quizOn}
                title={quizOn ? undefined : "Coming soon"}
                className={quizOn ? (mcqKind ? "bg-surface text-primary shadow-sm" : "") : "disabled:opacity-100"}
                onClick={() => quizOn && setMcqKind((value) => !value)}
              >
                Multiple choice
              </Button>
              <Button
                variant="quiet"
                size="sm"
                disabled={!quizOn}
                title={quizOn ? undefined : "Coming soon"}
                className={quizOn ? (writtenKind ? "bg-surface text-primary shadow-sm" : "") : "disabled:opacity-100"}
                onClick={() => quizOn && setWrittenKind((value) => !value)}
              >
                Written answer
              </Button>
            </div>
          </div>
          <SegmentedControl
            className={mixClass}
            label="Focus"
            value={focus}
            onChange={setFocus}
            options={[
              { value: "weak", label: "Weak topics" },
              { value: "due", label: "Due for review" },
              { value: "all", label: "Everything" },
            ]}
          />
          <Slider
            label={`Application mix (${applicationPct}%)`}
            min={0}
            max={50}
            value={applicationPct}
            disabled={!quizOn}
            title={quizOn ? undefined : "Coming soon"}
            onChange={(event) => setApplicationPct(Number(event.target.value))}
          />
        </div>
        <div className="flex flex-col items-start justify-between gap-sm sm:flex-row sm:items-center">
          <span className="inline-flex items-center gap-xs text-body-sm text-text-muted">
            <Icon name="timer" size="sm" />
            Estimated duration: ~
            {quizOn
              ? openSession?.estimated_minutes ?? estimatedMinutes
              : minutesFor(burst)}{" "}
            minutes
          </span>
          <div className="flex flex-wrap items-center gap-sm">
            <Button
              disabled={starting || sourceIds.length === 0}
              onClick={() =>
                start({
                  subjectId,
                  sourceIds,
                  mode: focus === "due" ? "review_due" : "practice",
                  burst,
                })
              }
            >
              <Icon name="bolt" size="sm" />
              {starting ? "Building your quiz…" : "Create & start quiz"}
            </Button>
          </div>
        </div>
      </Card>

      <div className="flex flex-col gap-sm">
        <div className="flex flex-col justify-between gap-sm sm:flex-row sm:items-center">
          <div className="flex flex-wrap items-center gap-sm">
            <h2 className="font-heading text-headline-sm text-foreground">Recommended for today</h2>
            <Badge label="Practice" tone="stable" />
          </div>
          <span className="text-body-sm text-text-muted">{recommended.length} quizzes ready for practice</span>
        </div>
        <div className="grid grid-cols-1 gap-md lg:grid-cols-3">
          {recommended.map((subject, index) => {
            const due = dueBySubject[subject.id] ?? 0;
            const topics = topicsBySubject[subject.id] ?? [];
            const lines = topics.slice(0, 2);
            return (
              <Card key={subject.id} className="flex flex-col justify-between gap-md p-md">
                <div className="flex flex-col gap-sm">
                  <div className="flex items-center justify-between gap-sm">
                    <Badge label={subject.name} tone="neutral" />
                    <Badge label={due > 0 ? "Urgent review" : "Scheduled"} tone={due > 0 ? "weak" : "stable"} />
                  </div>
                  <h3 className="font-heading text-headline-sm text-foreground">{subject.name}</h3>
                  <p className="text-body-sm text-text-muted">
                    {due} due · ~{minutesFor(due || 10)} min · {due > 0 ? "due now" : "nothing due"}
                  </p>
                  {lines.length ? (
                    <div className="grid grid-cols-1 gap-xs">
                      {lines.map((line) => (
                        <span key={line} className="inline-flex items-center gap-xs text-body-sm text-text-muted">
                          <Icon name="menu_book" size="sm" />
                          {line}
                        </span>
                      ))}
                    </div>
                  ) : null}
                  <p className="text-label-md text-foreground">
                    Last score{" "}
                    {quizOn && recommendations[subject.id]?.last_score != null
                      ? formatQuizScore(recommendations[subject.id].last_score!).label
                      : "—"}
                  </p>
                </div>
                <div className="flex flex-wrap items-center gap-sm">
                  <Button variant="secondary" size="sm" disabled title="Coming soon" className="disabled:opacity-100">
                    Preview scope
                  </Button>
                  <Button
                    size="sm"
                    disabled={starting}
                    onClick={() =>
                      start({
                        subjectId: subject.id,
                        mode: due > 0 ? "review_due" : "practice",
                        burst: due > 0 ? Math.min(10, due) : 10,
                      })
                    }
                  >
                    <Icon name="play_arrow" size="sm" />
                    Start
                  </Button>
                </div>
              </Card>
            );
          })}
        </div>
      </div>

      <div className="flex flex-col gap-sm">
        <div className="flex flex-col justify-between gap-sm lg:flex-row lg:items-end">
          <div>
            <h2 className="font-heading text-headline-sm text-foreground">Recent Assessment Results</h2>
            <p className="text-body-sm text-text-muted">
              Inspect question-level reasoning paths, grading rubrics, and generated flashcard exports.
            </p>
          </div>
          <div className="flex flex-wrap gap-xs">
            {resultFilters.map((filter, index) => (
              <FilterChip
                key={filter.label}
                label={quizOn ? filter.label : ["All", "Passed", "Needs retry"][index]}
                selected={index === resultFilter}
                disabled={!quizOn && index > 0}
                title={quizOn || index === 0 ? undefined : "Coming soon"}
                className={!quizOn && index > 0 ? "disabled:opacity-100" : ""}
                onClick={() => {
                  if (!quizOn && index > 0) return;
                  setResultFilter(index);
                  setFinishedOffset(0);
                }}
              />
            ))}
          </div>
        </div>
        <Card className="flex flex-col gap-sm p-md">
          {!quizOn ? (
            <EmptyState
              title="Quiz history unavailable"
              message="Finished quiz results appear here when quiz sessions are enabled."
            />
          ) : finished.length === 0 ? (
            <EmptyState title="No quiz results yet" message="Complete a quiz to see scores and retakes here." />
          ) : (
            finished.map((live) => {
              const score = formatQuizScore(live.score);
              return (
                <div
                  key={live.id}
                  className="grid grid-cols-1 items-center gap-sm rounded-md bg-muted/40 p-md lg:grid-cols-[minmax(0,1.5fr)_7.5rem_6.5rem_8.5rem_7.5rem_8rem_auto]"
                >
                  <div className="min-w-0">
                    <p className="truncate text-label-md font-semibold text-foreground">{live.concept}</p>
                    <p className="mt-xs truncate text-body-sm text-text-muted">
                      {names.get(live.subject_id) ?? "Subject"}
                    </p>
                  </div>
                  <span className="truncate text-body-sm text-text-muted">{formatWhen(live.ended_at)}</span>
                  <span className="truncate text-body-sm text-text-muted">—</span>
                  <span className="truncate text-body-sm text-text-muted">{formatDuration(live.duration_s)}</span>
                  <Badge label={score.label} tone={score.tone} />
                  <span className="truncate text-body-sm text-text-muted">{live.concept}</span>
                  <div className="flex gap-xs">
                    <Button variant="quiet" size="sm" onClick={() => resume(live.id)}>
                      Review
                    </Button>
                    <Button variant="quiet" size="sm" disabled={starting} onClick={() => retake(live.id)}>
                      Retake
                    </Button>
                  </div>
                </div>
              );
            })
          )}
          {quizOn && finished.length > 0 ? (
            <div className="flex flex-wrap items-center justify-between gap-sm pt-sm">
              <span className="text-body-sm text-text-muted">Showing {finished.length} recorded assessments</span>
              <div className="flex items-center gap-xs">
                <Button
                  variant="quiet"
                  size="sm"
                  disabled={finishedOffset === 0}
                  onClick={() => setFinishedOffset((value) => Math.max(0, value - finishedPageSize))}
                >
                  <Icon name="chevron_left" size="sm" />
                </Button>
                <span className="text-label-md text-text-muted">
                  Page {Math.floor(finishedOffset / finishedPageSize) + 1}
                </span>
                <Button
                  variant="quiet"
                  size="sm"
                  disabled={!finishedHasMore}
                  onClick={() => setFinishedOffset((value) => value + finishedPageSize)}
                >
                  <Icon name="chevron_right" size="sm" />
                </Button>
              </div>
            </div>
          ) : null}
        </Card>
      </div>
    </section>
  );
}
