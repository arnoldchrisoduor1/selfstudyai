import { useEffect, useMemo, useState } from "react";
import { useRouter } from "next/router";

import { Badge } from "@self-study/ui/Badge";
import { Button } from "@self-study/ui/Button";
import { Card } from "@self-study/ui/Card";
import { EmptyState } from "@self-study/ui/EmptyState";
import { ErrorState } from "@self-study/ui/ErrorState";
import { FilterChip } from "@self-study/ui/FilterChip";
import { Heatmap } from "@self-study/ui/Heatmap";
import { Icon } from "@self-study/ui/Icon";
import { Loader } from "@self-study/ui/Loader";
import { useToast } from "@self-study/ui/useToast";

import {
  createSession,
  downloadAnalyticsExport,
  getAnalyticsWindow,
  getConcepts,
  getDailyActivity,
  getDashboard,
  getDueQueue,
  getLearningSettings,
  getPointsBreakdown,
  getQuizInsights,
  getRetention,
  getStudyTime,
  getSyllabus,
  listFlags,
  listQuestions,
  listSources,
  listSubjects,
  listTests,
  listTopics,
  type AnalyticsWindow,
  type ConceptCounts,
  type DailyActivity,
  type Dashboard,
  type DueQueueItem,
  type FinalTest,
  type PointsBreakdown,
  type Question,
  type QuizInsightsReport,
  type RetentionReport,
  type StudyTimeReport,
} from "@/lib/api-client";
import { setActiveSessionId } from "@/lib/active-session";
import { basePath } from "@/lib/nav";
import { QuizInsights } from "@/components/QuizInsights";

type RangeId = "7" | "30" | "all" | "semester";

function rangeBounds(
  range: RangeId,
  activity: DailyActivity[],
  window: AnalyticsWindow | null,
): { from: string; to: string } | null {
  const today = new Date();
  const end = ymd(today);
  if (range === "semester") {
    if (window?.from && window?.to) return { from: window.from, to: window.to };
    return null;
  }
  if (range === "all") {
    if (activity.length === 0) return { from: end, to: end };
    const sorted = [...activity].map((row) => row.date).sort();
    return { from: sorted[0], to: end };
  }
  const days = range === "7" ? 7 : 30;
  return { from: ymd(addDays(today, -(days - 1))), to: end };
}

interface TopicRow {
  key: string;
  subjectId: string;
  topicId: string | null;
  title: string;
  curriculum: string;
  mastery: string;
  stability: string;
  lapses: string;
  status: string;
  tone: "strong" | "stable" | "review" | "weak" | "neutral";
  live: boolean;
}

function ymd(date: Date): string {
  const month = String(date.getMonth() + 1).padStart(2, "0");
  const day = String(date.getDate()).padStart(2, "0");
  return `${date.getFullYear()}-${month}-${day}`;
}

function addDays(date: Date, days: number): Date {
  const next = new Date(date);
  next.setDate(next.getDate() + days);
  return next;
}

function sliceWindow(rows: DailyActivity[], days: number | null, shiftDays: number): DailyActivity[] {
  const end = addDays(new Date(), -shiftDays);
  const endKey = ymd(end);
  if (days == null) return rows.filter((row) => row.date <= endKey);
  const startKey = ymd(addDays(end, -(days - 1)));
  return rows.filter((row) => row.date >= startKey && row.date <= endKey);
}

function hoursOf(rows: DailyActivity[]): number {
  const minutes = rows.reduce((sum, row) => sum + row.minutes_studied, 0);
  return minutes / 60;
}

function heatmapCells(rows: DailyActivity[]) {
  const byDate = new Map(rows.map((row) => [row.date, row]));
  const end = new Date();
  const start = addDays(end, -83);
  const mondayBack = (start.getDay() + 6) % 7;
  const cells = [];
  for (let cursor = addDays(start, -mondayBack); ymd(cursor) <= ymd(end); cursor = addDays(cursor, 1)) {
    const key = ymd(cursor);
    const row = byDate.get(key);
    cells.push({
      date: key,
      questions_answered: row?.questions_answered ?? 0,
      goal_met: row?.goal_met,
    });
  }
  return cells;
}

function Spark({ values, target }: { values: number[]; target?: number }) {
  const width = 320;
  const height = 120;
  const min = 50;
  const max = 100;
  const point = (value: number, index: number) => {
    const x = (index / Math.max(values.length - 1, 1)) * width;
    const y = height - ((value - min) / (max - min)) * height;
    return `${x},${y}`;
  };
  const targetY = target == null ? null : height - ((target - min) / (max - min)) * height;
  return (
    <svg viewBox={`0 0 ${width} ${height}`} className="h-32 w-full text-primary" role="img" aria-label="Retention curve">
      {targetY != null ? (
        <line x1="0" x2={width} y1={targetY} y2={targetY} stroke="currentColor" className="text-text-subtle" strokeDasharray="4 4" />
      ) : null}
      <polyline fill="none" stroke="currentColor" strokeWidth="2" points={values.map(point).join(" ")} />
    </svg>
  );
}

export function AnalyticsSection() {
  const router = useRouter();
  const { push } = useToast();
  const [range, setRange] = useState<RangeId>("30");
  const [dashboard, setDashboard] = useState<Dashboard | null>(null);
  const [quizInsights, setQuizInsights] = useState<QuizInsightsReport | null>(null);
  const [activity, setActivity] = useState<DailyActivity[]>([]);
  const [target, setTarget] = useState<number | null>(null);
  const [subjects, setSubjects] = useState(0);
  const [dueCount, setDueCount] = useState<number | null>(null);
  const [tests, setTests] = useState<FinalTest[]>([]);
  const [topics, setTopics] = useState<TopicRow[]>([]);
  const [status, setStatus] = useState<"loading" | "ready" | "error">("loading");
  const [starting, setStarting] = useState(false);
  const [retentionReport, setRetentionReport] = useState<RetentionReport | null>(null);
  const [concepts, setConcepts] = useState<ConceptCounts | null>(null);
  const [lapsesOnly, setLapsesOnly] = useState(false);
  const [syllabusOn, setSyllabusOn] = useState(false);
  const [reportingOn, setReportingOn] = useState(false);
  const [exportOn, setExportOn] = useState(false);
  const [studyOn, setStudyOn] = useState(false);
  const [pointsOn, setPointsOn] = useState(false);
  const [analyticsWindow, setAnalyticsWindow] = useState<AnalyticsWindow | null>(null);
  const [semesterActivity, setSemesterActivity] = useState<DailyActivity[] | null>(null);
  const [studyTime, setStudyTime] = useState<StudyTimeReport | null>(null);
  const [pointsBreakdown, setPointsBreakdown] = useState<PointsBreakdown | null>(null);
  const [exporting, setExporting] = useState(false);

  useEffect(() => {
    listFlags()
      .then((body) => {
        setReportingOn(body.flags.reporting_window === true);
        setExportOn(body.flags.analytics_export === true);
        setStudyOn(body.flags.study_time === true);
        setPointsOn(body.flags.points_breakdown === true);
      })
      .catch(() => {
        setReportingOn(false);
        setExportOn(false);
        setStudyOn(false);
        setPointsOn(false);
      });
  }, []);

  useEffect(() => {
    let live = true;
    getQuizInsights()
      .then((report) => {
        if (live) setQuizInsights(report);
      })
      .catch(() => {
        if (live) setQuizInsights(null);
      });
    return () => {
      live = false;
    };
  }, []);

  useEffect(() => {
    if (!reportingOn || range !== "semester") {
      setSemesterActivity(null);
      return;
    }
    let cancelled = false;
    getAnalyticsWindow()
      .then((win) => {
        if (cancelled) return;
        setAnalyticsWindow(win);
        if (!win.from || !win.to) {
          setSemesterActivity([]);
          return;
        }
        return getDailyActivity(win.from, win.to).then((rows) => {
          if (!cancelled) setSemesterActivity(rows);
        });
      })
      .catch(() => {
        if (!cancelled) {
          setAnalyticsWindow(null);
          setSemesterActivity([]);
        }
      });
    return () => {
      cancelled = true;
    };
  }, [range, reportingOn]);

  useEffect(() => {
    if (!studyOn && !pointsOn) return;
    const bounds = rangeBounds(range, activity, analyticsWindow);
    if (!bounds) {
      setStudyTime(null);
      setPointsBreakdown(null);
      return;
    }
    let cancelled = false;
    const tasks: Promise<void>[] = [];
    if (studyOn) {
      tasks.push(
        getStudyTime(bounds.from, bounds.to)
          .then((row) => {
            if (!cancelled) setStudyTime(row);
          })
          .catch(() => {
            if (!cancelled) setStudyTime(null);
          }),
      );
    }
    if (pointsOn) {
      tasks.push(
        getPointsBreakdown(bounds.from, bounds.to)
          .then((row) => {
            if (!cancelled) setPointsBreakdown(row);
          })
          .catch(() => {
            if (!cancelled) setPointsBreakdown(null);
          }),
      );
    }
    void Promise.all(tasks);
    return () => {
      cancelled = true;
    };
  }, [activity, analyticsWindow, pointsOn, range, studyOn]);

  useEffect(() => {
    Promise.allSettled([
      getDashboard(),
      getDailyActivity(),
      getLearningSettings(),
      listSubjects(),
      listTests(),
      getDueQueue(),
      listQuestions({}),
      listSources(),
    ]).then(async ([dash, days, learning, subjectRows, testRows, dueRows, questionRows, sourceRows]) => {
      if (dash.status === "rejected") {
        setStatus("error");
        return;
      }
      setDashboard(dash.value);
      if (days.status === "fulfilled") setActivity(days.value);
      if (learning.status === "fulfilled") setTarget(learning.value.settings.desired_retention);
      if (subjectRows.status === "fulfilled") setSubjects(subjectRows.value.length);
      if (testRows.status === "fulfilled") setTests(testRows.value);
      const due = dueRows.status === "fulfilled" ? dueRows.value : [];
      const questions = questionRows.status === "fulfilled" ? questionRows.value : [];
      setDueCount(due.length);
      const sources = sourceRows.status === "fulfilled" ? sourceRows.value : [];
      setTopics(await loadTopics(sources, questions, due));
      const [retentionResult, conceptResult] = await Promise.allSettled([getRetention(), getConcepts()]);
      if (retentionResult.status === "fulfilled") setRetentionReport(retentionResult.value);
      if (conceptResult.status === "fulfilled") setConcepts(conceptResult.value);
      if (subjectRows.status === "fulfilled") {
        const pages = await Promise.allSettled(subjectRows.value.map((subject) => getSyllabus(subject.id)));
        const live = pages.flatMap((page, index) => {
          if (page.status !== "fulfilled") return [];
          const subject = subjectRows.value[index];
          return page.value.modules.map((module) => ({
            key: module.id,
            subjectId: subject.id,
            topicId: module.id,
            title: module.title,
            curriculum: subject.name,
            mastery: `${module.mastery_pct}%`,
            stability: module.stability_band,
            lapses: String(module.lapse_count),
            status: module.status,
            tone: (module.status === "strong" || module.status === "stable" || module.status === "review"
              ? module.status
              : "neutral") as TopicRow["tone"],
            live: true,
          }));
        });
        if (live.length) {
          setSyllabusOn(true);
          setTopics(live);
        }
      }
      setStatus("ready");
    });
  }, []);

  useEffect(() => {
    if (!syllabusOn) return;
    let cancelled = false;
    listSubjects()
      .then(async (subjectRows) => {
        const pages = await Promise.allSettled(subjectRows.map((subject) => getSyllabus(subject.id, lapsesOnly)));
        if (cancelled) return;
        setTopics(
          pages.flatMap((page, index) => {
            if (page.status !== "fulfilled") return [];
            const subject = subjectRows[index];
            return page.value.modules.map((module) => ({
              key: module.id,
              subjectId: subject.id,
              topicId: module.id,
              title: module.title,
              curriculum: subject.name,
              mastery: `${module.mastery_pct}%`,
              stability: module.stability_band,
              lapses: String(module.lapse_count),
              status: module.status,
              tone: (module.status === "strong" || module.status === "stable" || module.status === "review"
                ? module.status
                : "neutral") as TopicRow["tone"],
              live: true,
            }));
          }),
        );
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
    };
  }, [lapsesOnly, syllabusOn]);

  const days = range === "all" || range === "semester" ? null : Number(range);
  const activityForRange =
    range === "semester" && reportingOn && semesterActivity != null ? semesterActivity : activity;
  const current = useMemo(() => {
    if (range === "semester") return activityForRange;
    return sliceWindow(activityForRange, days, 0);
  }, [activityForRange, days, range]);
  const previous = useMemo(() => {
    if (range === "semester" || days == null) return [];
    return sliceWindow(activityForRange, days, days);
  }, [activityForRange, days, range]);
  const studyHours = hoursOf(current);
  const previousHours = hoursOf(previous);
  const studyDelta =
    previousHours > 0 ? `${studyHours >= previousHours ? "+" : ""}${(((studyHours - previousHours) / previousHours) * 100).toFixed(1)}%` : null;
  const perDay = current.length ? studyHours / current.length : 0;
  const pointsTotal = dashboard?.total_points ?? 0;
  const pointBase =
    pointsOn && pointsBreakdown && pointsBreakdown.total > 0
      ? pointsBreakdown.total
      : pointsTotal;

  const loadRows =
    studyOn && studyTime && studyTime.by_subject.length
      ? studyTime.by_subject.map((row) => {
          const hours = row.minutes / 60;
          const pct =
            studyTime.total_minutes > 0 ? Math.round((row.minutes / studyTime.total_minutes) * 100) : 0;
          return { label: row.name, hours: hours.toFixed(1), pct };
        })
      : [];

  const modalityParts =
    studyOn && studyTime
      ? (() => {
          const total =
            studyTime.by_modality.review +
            studyTime.by_modality.quiz +
            studyTime.by_modality.test +
            studyTime.by_modality.ingest;
          const pct = (value: number) => (total > 0 ? Math.round((value / total) * 100) : 0);
          return [
            { label: "Review", pct: pct(studyTime.by_modality.review) },
            { label: "Quiz", pct: pct(studyTime.by_modality.quiz) },
            { label: "Test", pct: pct(studyTime.by_modality.test) },
            { label: "Ingest", pct: pct(studyTime.by_modality.ingest) },
          ];
        })()
      : [];

  const peakCopy =
    studyOn && studyTime?.peak
      ? `Peak study window: ${studyTime.peak.start_hour}:00–${studyTime.peak.end_hour}:00 (${studyTime.peak.minutes} min)`
      : null;

  const pointParts =
    pointsOn && pointsBreakdown && pointsBreakdown.total > 0
      ? [
          { label: "Reviews", pct: Math.round((pointsBreakdown.reviews / pointsBreakdown.total) * 100) },
          { label: "Quizzes", pct: Math.round((pointsBreakdown.quizzes / pointsBreakdown.total) * 100) },
          { label: "Gold", pct: Math.round((pointsBreakdown.gold / pointsBreakdown.total) * 100) },
          { label: "Streak", pct: Math.round((pointsBreakdown.streak / pointsBreakdown.total) * 100) },
        ]
      : [];

  const topicRows = topics.filter((row) => !lapsesOnly || Number(row.lapses) > 0);

  async function exportReport() {
    const bounds = rangeBounds(range, activity, analyticsWindow);
    if (!bounds) {
      push("Set a reporting window first", "warning");
      return;
    }
    setExporting(true);
    try {
      await downloadAnalyticsExport(bounds.from, bounds.to);
      push("Export downloaded", "success");
    } catch {
      push("Export failed", "error");
    } finally {
      setExporting(false);
    }
  }
  const cells = useMemo(() => heatmapCells(activity), [activity]);
  const scored = useMemo(
    () =>
      tests
        .filter((test) => test.score != null)
        .sort((a, b) => (a.submitted_at ?? a.created_at).localeCompare(b.submitted_at ?? b.created_at)),
    [tests],
  );
  const targetPct = target == null ? 90 : Math.round(target * 1000) / 10;

  async function practice(row: TopicRow) {
    if (!row.live || !row.subjectId) return;
    setStarting(true);
    try {
      const session = await createSession({
        subject_id: row.subjectId,
        scope: { source_ids: [], topic_ids: row.topicId ? [row.topicId] : [] },
        grounding_mode: "notes",
        burst_size: 4,
        mode: "practice",
      });
      setActiveSessionId(session.id);
      await router.push(`${basePath}/study/session/?id=${session.id}`);
    } catch {
      push("Could not start practice", "error");
    } finally {
      setStarting(false);
    }
  }

  if (status === "loading") return <Loader label="Loading analytics" />;
  if (status === "error" || !dashboard) {
    return <ErrorState title="Analytics unavailable" message="The API did not respond." />;
  }

  const todayLabel = new Date().toLocaleDateString("en-US", {
    weekday: "short",
    month: "short",
    day: "numeric",
    year: "numeric",
  });

  return (
    <section className="flex w-full min-w-0 flex-col gap-lg pb-xl" data-testid="analytics">
      <header className="flex flex-col justify-between gap-md min-[795px]:flex-row min-[795px]:items-end">
        <div className="flex flex-col gap-xs">
          <div className="flex items-center gap-xs text-label-sm uppercase tracking-wide text-text-muted">
            <span>Workspace</span>
            <span>/</span>
            <span className="text-primary">Analytics</span>
          </div>
          <h1 className="font-heading text-headline-lg text-foreground">Analytics</h1>
          <p className="text-body-md text-text-muted">Track retention velocity, syllabus mastery, and test progress</p>
        </div>
        <div className="flex flex-wrap items-center gap-sm">
          <FilterChip label="7 days" selected={range === "7"} onClick={() => setRange("7")} />
          <FilterChip label="30 days" selected={range === "30"} onClick={() => setRange("30")} />
          <FilterChip
            label="Semester"
            selected={range === "semester"}
            disabled={!reportingOn}
            title={reportingOn ? undefined : "Coming soon"}
            className={reportingOn ? "" : "disabled:opacity-100"}
            onClick={() => reportingOn && setRange("semester")}
          />
          <FilterChip label="All time" selected={range === "all"} onClick={() => setRange("all")} />
          <Button
            variant="secondary"
            disabled={!exportOn || exporting}
            title={exportOn ? undefined : "Coming soon"}
            className={exportOn ? "" : "disabled:opacity-100"}
            onClick={() => void exportReport()}
          >
            <Icon name="download" size="sm" />
            Export report
          </Button>
        </div>
      </header>

      <div className="grid min-w-0 grid-cols-1 gap-md sm:grid-cols-2 min-[795px]:grid-cols-[repeat(4,minmax(0,1fr))]">
        <Card className="flex min-w-0 flex-col justify-between gap-sm overflow-hidden p-md">
          <div className="flex min-w-0 items-center justify-between gap-xs text-label-sm uppercase tracking-wide text-text-muted [&>span]:min-w-0">
            <span>Study Time</span>
            <Icon name="schedule" size="sm" />
          </div>
          <div>
            <div className="flex flex-wrap items-baseline gap-xs">
              <span className="font-heading text-headline-md text-foreground">{studyHours.toFixed(1)}</span>
              <span className="text-body-sm text-text-muted">hrs</span>
              {studyDelta ? <span className="text-label-sm text-status-strong">{studyDelta}</span> : null}
            </div>
            <p className="mt-xs text-body-sm text-text-muted">
              Averaging {perDay.toFixed(1)} hrs/day across {subjects} subjects
            </p>
          </div>
        </Card>
        <Card className="flex min-w-0 flex-col justify-between gap-sm overflow-hidden p-md">
          <div className="flex min-w-0 items-center justify-between gap-xs text-label-sm uppercase tracking-wide text-text-muted [&>span]:min-w-0">
            <span>Retention Rate</span>
            <Icon name="neurology" size="sm" />
          </div>
          <div>
            <div className="flex flex-wrap items-baseline gap-xs">
              <span className="font-heading text-headline-md text-foreground">
                {retentionReport ? `${Math.round(retentionReport.retention * 100)}%` : "—"}
              </span>
              {retentionReport ? (
                <span className="text-label-sm text-status-strong">
                  {retentionReport.retention_delta >= 0 ? "+" : ""}
                  {Math.round(retentionReport.retention_delta * 100)} pts
                </span>
              ) : null}
            </div>
            <p className="mt-xs text-body-sm text-text-muted">Targeting {targetPct.toFixed(1)}% optimal recall balance</p>
          </div>
        </Card>
        <Card className="flex min-w-0 flex-col justify-between gap-sm overflow-hidden p-md">
          <div className="flex min-w-0 items-center justify-between gap-xs text-label-sm uppercase tracking-wide text-text-muted [&>span]:min-w-0">
            <span>Concepts Mastered</span>
            <Icon name="verified" size="sm" />
          </div>
          <div>
            <div className="flex flex-wrap items-baseline gap-xs">
              <span className="font-heading text-headline-md text-foreground">
                {concepts ? concepts.mastered : "—"}
              </span>
              <span className="text-body-sm text-text-muted">of {concepts ? concepts.total : "—"}</span>
            </div>
            <p className="mt-xs text-body-sm text-text-muted">
              {concepts ? `${concepts.mastered} mastered in your vault` : "Answer questions to track mastered concepts."}
              {dueCount != null ? ` · ${dueCount} due now` : ""}
            </p>
          </div>
        </Card>
        <Card className="flex min-w-0 flex-col justify-between gap-sm overflow-hidden p-md">
          <div className="flex min-w-0 items-center justify-between gap-xs text-label-sm uppercase tracking-wide text-text-muted [&>span]:min-w-0">
            <span>Knowledge Score</span>
            <Icon name="workspace_premium" size="sm" />
          </div>
          <div>
            <div className="flex flex-wrap items-baseline gap-xs">
              <span className="font-heading text-headline-md text-foreground">
                {dashboard.knowledge_score ?? "—"}
              </span>
              {dashboard.knowledge_band ? (
                <Badge
                  label={dashboard.knowledge_band}
                  tone={dashboard.knowledge_band === "building" ? "review" : "strong"}
                />
              ) : null}
            </div>
            <p className="mt-xs text-body-sm text-text-muted">
              {dashboard.knowledge_score != null
                ? "Composite score from reviews, quizzes, and tests."
                : "Study activity will build your knowledge score."}
            </p>
          </div>
        </Card>
      </div>

      <QuizInsights report={quizInsights} />

      <div className="grid min-w-0 grid-cols-1 items-start gap-md min-[795px]:grid-cols-12 [&>*]:min-w-0">
        <Card className="flex flex-col gap-md p-lg min-[795px]:col-span-8">
          <div className="flex flex-col justify-between gap-sm sm:flex-row sm:items-center">
            <div>
              <h2 className="font-heading text-headline-sm text-foreground">Retention Rate Decay &amp; Target Efficacy</h2>
              <p className="text-body-sm text-text-muted">
                Recall probability over elapsed intervals compared against target threshold
              </p>
            </div>
            <div className="flex flex-wrap gap-sm text-label-sm text-text-muted">
              <span>Actual Retention</span>
              <span>Target {targetPct.toFixed(0)}%</span>
            </div>
          </div>
          {retentionReport && retentionReport.by_elapsed_day.length ? (
            <>
              <Spark
                values={retentionReport.by_elapsed_day.map((bucket) => Math.round(bucket.retention * 100))}
                target={Math.round(retentionReport.desired_retention * 100)}
              />
              <div className="grid grid-cols-3 gap-xs text-center text-label-sm text-text-muted sm:grid-cols-6">
                {retentionReport.by_elapsed_day.map((bucket) => (
                  <span key={bucket.elapsed_days}>
                    {bucket.elapsed_days}d ({Math.round(bucket.retention * 100)}%)
                  </span>
                ))}
              </div>
            </>
          ) : (
            <EmptyState
              title="No retention curve yet"
              message="Complete spaced-repetition reviews to chart recall over time."
            />
          )}
          <div className="flex flex-col justify-between gap-sm rounded-md bg-muted p-sm sm:flex-row sm:items-center">
            <p className="text-body-sm text-text-muted">Adjust desired retention and FSRS weights in settings.</p>
            <Button variant="secondary" size="sm" onClick={() => router.push(`${basePath}/settings/`)}>
              Adjust Parameters
            </Button>
          </div>
        </Card>
        <Card className="flex flex-col gap-md p-lg min-[795px]:col-span-4">
          <div>
            <h2 className="font-heading text-headline-sm text-foreground">Cognitive Load &amp; Distribution</h2>
            <p className="text-body-sm text-text-muted">Study volume allocation across active curricula and learning formats.</p>
          </div>
          {studyOn && loadRows.length === 0 && modalityParts.length === 0 ? (
            <EmptyState title="No study time data" message="Time spent reviewing and quizzing will appear here." />
          ) : !studyOn ? (
            <p className="text-body-sm text-text-muted">Study time breakdown is not enabled for this workspace.</p>
          ) : (
            <>
              <div className="flex flex-col gap-sm">
                {loadRows.map((row) => (
                  <div key={row.label}>
                    <div className="flex items-center justify-between text-label-md">
                      <span className="text-foreground">{row.label}</span>
                      <span className="text-text-muted">
                        {row.hours} ({row.pct}%)
                      </span>
                    </div>
                    <div className="mt-xs h-1.5 overflow-hidden rounded-full bg-muted">
                      <div className="h-full rounded-full bg-primary" style={{ width: `${row.pct}%` }} />
                    </div>
                  </div>
                ))}
              </div>
              {modalityParts.length ? (
                <div>
                  <p className="text-label-sm uppercase tracking-wide text-text-muted">Study Modality Mix</p>
                  <div className="mt-sm flex h-2 overflow-hidden rounded-full">
                    {modalityParts.map((part, index) => (
                      <div
                        key={part.label}
                        className={
                          index === 0
                            ? "bg-primary"
                            : index === 1
                              ? "bg-secondary"
                              : index === 2
                                ? "bg-status-review"
                                : "bg-muted-foreground"
                        }
                        style={{ width: `${part.pct}%` }}
                      />
                    ))}
                  </div>
                  <div className="mt-sm flex flex-wrap gap-sm text-label-sm text-text-muted">
                    {modalityParts.map((part) => (
                      <span key={part.label}>
                        {part.label} {part.pct}%
                      </span>
                    ))}
                  </div>
                </div>
              ) : null}
              {peakCopy ? <p className="text-body-sm text-text-muted">{peakCopy}</p> : null}
            </>
          )}
        </Card>
      </div>

      <div className="grid min-w-0 grid-cols-1 items-start gap-md min-[795px]:grid-cols-12 [&>*]:min-w-0">
        <Card className="flex flex-col gap-md p-lg min-[795px]:col-span-8">
          <div className="flex flex-col justify-between gap-sm sm:flex-row sm:items-center">
            <div>
              <h2 className="font-heading text-headline-sm text-foreground">Study Activity</h2>
              <p className="text-body-sm text-text-muted">Daily active study distribution and revision frequency</p>
            </div>
            <span className="inline-flex items-center gap-xs text-label-md text-status-review">
              <Icon name="local_fire_department" size="sm" />
              Current streak {dashboard.streak.current} days · Longest {dashboard.streak.longest} days
            </span>
          </div>
          <Heatmap days={cells} />
          <p className="text-label-sm text-text-muted">Today is {todayLabel}</p>
        </Card>
        <Card className="flex flex-col gap-md p-lg min-[795px]:col-span-4">
          <div>
            <h2 className="font-heading text-headline-sm text-foreground">Points Breakdown</h2>
            <div className="mt-sm flex items-baseline gap-xs">
              <span className="font-heading text-headline-md text-foreground">{pointBase.toLocaleString("en-US")}</span>
              <span className="text-body-sm text-text-muted">pts</span>
            </div>
            <p className="text-body-sm text-text-muted">Earned this semester toward syllabus milestones</p>
          </div>
          {pointParts.length ? (
            <div className="flex flex-col gap-sm">
              {pointParts.map((part) => (
                <div key={part.label} className="flex items-center justify-between text-label-md">
                  <span className="text-foreground">{part.label}</span>
                  <span className="text-text-muted">
                    {Math.round((pointBase * part.pct) / 100).toLocaleString("en-US")} pts ({part.pct}%)
                  </span>
                </div>
              ))}
            </div>
          ) : (
            <EmptyState title="No points breakdown" message="Earn points from reviews and quizzes to see the split." />
          )}
          <p className="text-label-md text-text-muted">Tier rank · Level {dashboard.level}</p>
        </Card>
      </div>

      <Card className="flex min-w-0 flex-col gap-md overflow-hidden p-lg">
        <div className="flex flex-col justify-between gap-sm sm:flex-row sm:items-center">
          <div>
            <h2 className="font-heading text-headline-sm text-foreground">Curriculum Topic Competency &amp; Lapse Frequency</h2>
            <p className="text-body-sm text-text-muted">
              Local evaluation analytics detailing concept retrievability, stability intervals, and remediation priorities.
            </p>
          </div>
          <Button
            variant="secondary"
            size="sm"
            disabled={!syllabusOn}
            title={syllabusOn ? undefined : "Coming soon"}
            className="disabled:opacity-100"
            onClick={() => setLapsesOnly((current) => !current)}
          >
            <Icon name="filter_list" size="sm" />
            {lapsesOnly ? "Show all topics" : "Filter Lapses"}
          </Button>
        </div>
        {topicRows.length === 0 ? (
          <EmptyState
            title="No topic analytics yet"
            message="Add sources and review cards to see mastery and lapses by topic."
          />
        ) : (
          <div className="min-w-0 overflow-x-auto">
            <div className="flex min-w-[36rem] flex-col gap-sm">
              <div className="grid grid-cols-[minmax(0,1.6fr)_5rem_7rem_5rem_7rem_auto] gap-sm text-label-sm uppercase tracking-wide text-text-muted">
                <span>Topic &amp; Curriculum</span>
                <span>Mastery</span>
                <span>Stability</span>
                <span>Lapses</span>
                <span>Status</span>
                <span>Actions</span>
              </div>
              {topicRows.map((row) => (
                <div
                  key={row.key}
                  className="grid grid-cols-[minmax(0,1.6fr)_5rem_7rem_5rem_7rem_auto] items-center gap-sm rounded-md bg-muted/40 p-sm"
                >
                  <div className="min-w-0">
                    <p className="truncate text-label-md font-semibold text-foreground">{row.title}</p>
                    <p className="truncate text-body-sm text-text-muted">{row.curriculum}</p>
                  </div>
                  <span className="text-label-md text-foreground">{row.mastery}</span>
                  <span className="truncate text-body-sm text-text-muted">{row.stability}</span>
                  <span className="text-body-sm text-text-muted">{row.lapses}</span>
                  <Badge label={row.status} tone={row.tone} />
                  <div className="flex gap-xs">
                    <Button
                      variant="quiet"
                      size="sm"
                      disabled={!row.live || starting}
                      title={row.live ? undefined : "Coming soon"}
                      className="disabled:opacity-100"
                      onClick={() => practice(row)}
                    >
                      Practice
                    </Button>
                    <Button variant="quiet" size="sm" disabled title="Coming soon" className="disabled:opacity-100">
                      Details
                    </Button>
                  </div>
                </div>
              ))}
            </div>
          </div>
        )}
      </Card>

      <Card className="flex flex-col gap-md p-lg">
        <div className="flex flex-col justify-between gap-sm sm:flex-row sm:items-center">
          <div>
            <h2 className="font-heading text-headline-sm text-foreground">Test Score Progression Over Time</h2>
            <p className="text-body-sm text-text-muted">Score trajectories across timed examinations and practice papers</p>
          </div>
        </div>
        {scored.length === 0 ? (
          <EmptyState title="No test scores yet" message="Submit a final test to track score progression here." />
        ) : (
          <>
            <Spark values={scored.map((test) => Math.round((test.score ?? 0) * 100))} />
            <div className="grid grid-cols-2 gap-xs text-center text-label-sm text-text-muted sm:grid-cols-5">
              {scored.map((test) => (
                <span key={test.id}>
                  {new Date(test.submitted_at ?? test.created_at).toLocaleDateString("en-US", {
                    month: "short",
                    day: "numeric",
                  })}
                  <span className="block">{Math.round((test.score ?? 0) * 100)}%</span>
                </span>
              ))}
            </div>
            <div className="flex flex-wrap items-center justify-between gap-sm text-body-sm text-text-muted">
              <span>
                {scored.length >= 2
                  ? `${scored[scored.length - 1].score! >= scored[0].score! ? "+" : ""}${Math.round(((scored[scored.length - 1].score ?? 0) - (scored[0].score ?? 0)) * 100)} pts from first scored test to latest`
                  : "Complete another test to compare scores over time."}
              </span>
              <span>Updated {todayLabel}</span>
            </div>
          </>
        )}
      </Card>
    </section>
  );
}

async function loadTopics(
  sources: { id: string; subject_id: string; title: string }[],
  questions: Question[],
  due: DueQueueItem[],
): Promise<TopicRow[]> {
  const cards = new Map(due.map((item) => [item.question_id, item.card_state]));
  const rows: TopicRow[] = [];
  for (const source of sources.slice(0, 4)) {
    let topics: { id: string; title: string }[] = [];
    try {
      topics = await listTopics(source.id, true);
    } catch {
      continue;
    }
    for (const topic of topics) {
      const related = questions.filter((question) => question.topic_id === topic.id);
      const states = related.map((question) => cards.get(question.id)).filter((state) => state != null);
      const lapses = states.reduce((sum, state) => sum + (state?.lapses ?? 0), 0);
      const stabilityValues = states.map((state) => state?.stability ?? 0);
      const stability = stabilityValues.length
        ? stabilityValues.reduce((sum, value) => sum + value, 0) / stabilityValues.length
        : null;
      rows.push({
        key: topic.id,
        subjectId: source.subject_id,
        topicId: topic.id,
        title: topic.title,
        curriculum: source.title,
        mastery: "—",
        stability: stability == null ? "—" : `${stability.toFixed(1)} days`,
        lapses: states.length ? `${lapses} ${lapses === 1 ? "lapse" : "lapses"}` : "—",
        status: lapses >= 3 ? "Review Priority" : lapses > 0 ? "On Track" : "No due cards",
        tone: lapses >= 3 ? "weak" : lapses > 0 ? "review" : "neutral",
        live: true,
      });
    }
  }
  return rows.filter((row) => row.lapses !== "—").slice(0, 5);
}
