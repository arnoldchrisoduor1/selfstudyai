import { useEffect, useMemo, useState, type FormEvent, type ReactNode } from "react";
import { useRouter } from "next/router";

import { Badge } from "@self-study/ui/Badge";
import { Button } from "@self-study/ui/Button";
import { Card } from "@self-study/ui/Card";
import { EmptyState } from "@self-study/ui/EmptyState";
import { FilterChip } from "@self-study/ui/FilterChip";
import { Icon } from "@self-study/ui/Icon";
import { Loader } from "@self-study/ui/Loader";
import { SearchInput } from "@self-study/ui/SearchInput";
import { Skeleton } from "@self-study/ui/Skeleton";

import {
  createSession,
  getDailyActivity,
  getDashboard,
  getDueQueueLoad,
  getNextBatch,
  getLearningSettings,
  getResumePlan,
  getSubjectProgress,
  getUpcomingTest,
  listActivity,
  listFlags,
  listProfiles,
  listQuestions,
  listSubjects,
  searchAnswer,
  type ActivityItem,
  type ActivityKind,
  type DailyActivity,
  type SearchAnswerCitation,
  type MasteryRow,
  type NextBatch,
  type SubjectProgress,
  type UpcomingTest,
} from "@/lib/api-client";
import { setActiveSessionId } from "@/lib/active-session";
import { basePath } from "@/lib/nav";

type RangeKey = "7" | "30" | "90";
type SubjectDot = "primary" | "secondary" | "review";

const SUBJECT_DOTS: SubjectDot[] = ["primary", "secondary", "review"];

interface ChartDay {
  label: string;
  points: number;
  questions: number;
  today: boolean;
  retention: number | null;
  cardsMastered: number | null;
}

interface LiveSubject {
  id: string;
  name: string;
  description: string | null;
}

interface LiveOverview {
  name: string | null;
  due: number | null;
  streak: number | null;
  answered: number | null;
  goal: number | null;
  retentionPct: number | null;
  weeklyPoints: number;
  weeklyDeltaPct: number | null;
  gold: number | null;
  goldCount: number | null;
  goldDelta: number | null;
  knowledge: number | null;
  knowledgeDelta: number | null;
  mastered: number | null;
  masteredDelta: number | null;
  stabilityPct: number | null;
  subjects: LiveSubject[];
  days: ChartDay[];
  activity: DailyActivity[];
  weak: MasteryRow[];
}

const dotClass: Record<SubjectDot, string> = {
  primary: "bg-primary",
  secondary: "bg-secondary",
  review: "bg-status-review",
};

const barClass: Record<SubjectDot, string> = {
  primary: "bg-primary",
  secondary: "bg-secondary",
  review: "bg-status-review",
};

function iso(date: Date): string {
  const month = String(date.getMonth() + 1).padStart(2, "0");
  const day = String(date.getDate()).padStart(2, "0");
  return `${date.getFullYear()}-${month}-${day}`;
}

function addDays(date: Date, days: number): Date {
  const next = new Date(date);
  next.setDate(next.getDate() + days);
  return next;
}

function greeting(date: Date): string {
  const hour = date.getHours();
  if (hour < 12) return "Good morning";
  if (hour < 17) return "Good afternoon";
  return "Good evening";
}

function activityVisual(kind: ActivityKind): { icon: string; iconTone: "primary" | "review" } {
  switch (kind) {
    case "review":
      return { icon: "neurology", iconTone: "review" };
    case "quiz":
      return { icon: "quiz", iconTone: "primary" };
    case "gold":
      return { icon: "workspace_premium", iconTone: "primary" };
    case "test":
      return { icon: "assignment", iconTone: "primary" };
    default:
      return { icon: "upload", iconTone: "primary" };
  }
}

function formatWhen(iso: string): string {
  const then = new Date(iso);
  const diffMs = Date.now() - then.getTime();
  const minutes = Math.max(0, Math.floor(diffMs / 60000));
  if (minutes < 60) return `${minutes}m ago`;
  const hours = Math.floor(minutes / 60);
  if (hours < 48) return `${hours}h ago`;
  return then.toLocaleDateString("en-US", { month: "short", day: "numeric" });
}

function formatCount(value: number): string {
  return new Intl.NumberFormat("en-US").format(value);
}

function dayLabel(date: Date, today: boolean): string {
  const label = date.toLocaleDateString("en-US", {
    weekday: "short",
    month: "short",
    day: "numeric",
  });
  return today ? `${label} (Today)` : label;
}

function buildDays(rows: DailyActivity[], count: number, today: Date): ChartDay[] {
  const byDate = new Map(rows.map((row) => [row.date, row]));
  return Array.from({ length: count }, (_, index) => {
    const date = addDays(today, index - (count - 1));
    const key = iso(date);
    const row = byDate.get(key);
    const isToday = key === iso(today);
    return {
      label: dayLabel(date, isToday),
      points: row?.points_earned ?? 0,
      questions: row?.questions_answered ?? 0,
      today: isToday,
      retention: row && "retention" in row ? row.retention ?? null : null,
      cardsMastered: row && row.cards_mastered != null ? row.cards_mastered : null,
    };
  });
}

function sumPoints(rows: DailyActivity[], start: string, end: string): number {
  return rows.reduce((total, row) => {
    if (row.date < start || row.date > end) return total;
    return total + row.points_earned;
  }, 0);
}

function dash(value: number | null | undefined): string {
  return value == null ? "—" : String(value);
}

function Meter({ value, tone }: { value: number; tone: SubjectDot }) {
  const width = Math.max(0, Math.min(100, value));
  return (
    <div className="h-sm w-full overflow-hidden rounded-full bg-surface-dim">
      <div className={`h-full rounded-full ${barClass[tone]}`} style={{ width: `${width}%` }} />
    </div>
  );
}

function DayRing({ pct }: { pct: number }) {
  const radius = 13;
  const circumference = 2 * Math.PI * radius;
  const offset = circumference * (1 - Math.max(0, Math.min(100, pct)) / 100);
  return (
    <div className="relative h-logo w-logo shrink-0">
      <svg viewBox="0 0 32 32" className="h-logo w-logo -rotate-90">
        <circle cx="16" cy="16" r={radius} fill="none" className="stroke-border" strokeWidth="3" />
        <circle
          cx="16"
          cy="16"
          r={radius}
          fill="none"
          className="stroke-primary"
          strokeWidth="3"
          strokeLinecap="round"
          strokeDasharray={circumference}
          strokeDashoffset={offset}
        />
      </svg>
      <span className="absolute inset-0 flex items-center justify-center text-label-sm font-bold text-foreground">
        {Math.round(pct)}%
      </span>
    </div>
  );
}

function Metric({
  label,
  value,
  suffix,
  delta,
  deltaTone = "primary",
  detail,
}: {
  label: string;
  value: string;
  suffix?: string;
  delta?: ReactNode;
  deltaTone?: "primary" | "review";
  detail: string;
}) {
  return (
    <Card className="flex min-w-0 flex-col justify-between rounded-card p-md shadow-sm transition-shadow duration-fast hover:shadow-md">
      <div>
        <span className="truncate text-label-md font-semibold text-text-muted">{label}</span>
        <div className="mt-xs flex items-baseline gap-xs">
          <span className="truncate text-headline-lg font-bold leading-none text-foreground">{value}</span>
          {suffix ? <span className="text-body-sm text-text-muted">{suffix}</span> : null}
        </div>
      </div>
      <div className="mt-sm border-t border-border pt-xs">
        {delta ? (
          <div
            className={`flex items-center gap-xs truncate text-label-md font-semibold leading-tight ${
              deltaTone === "review" ? "text-status-review" : "text-primary"
            }`}
          >
            {delta}
          </div>
        ) : null}
        <p className="mt-xs truncate text-label-md leading-tight text-text-muted">{detail}</p>
      </div>
    </Card>
  );
}

function SoonButton({
  children,
  variant = "secondary",
  className,
}: {
  children: ReactNode;
  variant?: "primary" | "secondary" | "quiet";
  className?: string;
}) {
  return (
    <Button variant={variant} className={className} disabled title="Coming soon">
      {children}
    </Button>
  );
}

function PointsChart({ days, liveRetention }: { days: ChartDay[]; liveRetention: boolean }) {
  const width = 700;
  const height = 160;
  const baseline = 150;
  const ceiling = Math.max(100, ...days.map((day) => day.points), 1);
  const slot = width / Math.max(days.length, 1);
  const bars = days.map((day, index) => {
    const barHeight = Math.max(4, (day.points / ceiling) * (baseline - 16));
    return {
      ...day,
      x: slot * index + slot / 2 - 16,
      y: baseline - barHeight,
      height: barHeight,
    };
  });
  const points = days.flatMap((day, index) => {
    if (!liveRetention || day.retention == null) return [];
    const value = day.retention * 100;
    const y = baseline - ((Math.max(70, Math.min(100, value)) - 70) / 30) * (baseline - 16);
    return [{ x: slot * index + slot / 2, y }];
  });
  const line = points.map((point, index) => `${index === 0 ? "M" : "L"}${point.x} ${point.y}`).join(" ");
  const area =
    points.length > 0
      ? `${line} L${points[points.length - 1].x} ${baseline} L${points[0].x} ${baseline} Z`
      : "";
  const peak = bars.reduce((best, bar) => (bar.points > best.points ? bar : best), bars[0]);
  const ticks = [ceiling, Math.round(ceiling * 0.66), Math.round(ceiling * 0.33), 0];

  return (
    <div className="flex min-w-0 flex-col gap-sm">
      <div className="flex min-w-0 items-stretch gap-sm">
        <div className="flex shrink-0 flex-col justify-between py-xs text-right text-label-sm text-text-subtle">
          {ticks.map((tick) => (
            <span key={tick}>{formatCount(tick)}</span>
          ))}
        </div>
        <div className="relative min-w-0 flex-1">
          <svg viewBox={`0 0 ${width} ${height}`} className="h-auto w-full overflow-visible">
            {[16, 60, 104].map((y) => (
              <line
                key={y}
                x1="0"
                x2={width}
                y1={y}
                y2={y}
                className="stroke-border"
                strokeDasharray="3 3"
              />
            ))}
            <line x1="0" x2={width} y1={baseline} y2={baseline} className="stroke-border" />
            {bars.map((bar) => (
              <rect
                key={bar.label}
                x={bar.x}
                y={bar.y}
                width="32"
                height={bar.height}
                rx="4"
                fill={bar.today ? "rgb(var(--color-primary-rgb) / 0.15)" : "rgb(var(--color-primary-rgb) / 0.45)"}
                stroke={bar.today ? "var(--color-primary)" : "none"}
                strokeDasharray={bar.today ? "3 3" : undefined}
              />
            ))}
            {area ? <path d={area} fill="rgb(var(--color-primary-rgb) / 0.12)" /> : null}
            {line ? (
              <path d={line} fill="none" stroke="var(--color-primary)" strokeWidth="2.5" strokeLinecap="round" />
            ) : null}
          </svg>
          {peak ? (
            <div
              className="pointer-events-none absolute top-0 flex -translate-x-1/2 flex-col items-center rounded-card border border-border bg-foreground px-sm py-xs text-background shadow-md"
              style={{ left: `${(peak.x / width) * 100}%` }}
            >
              <span className="whitespace-nowrap text-label-sm font-semibold">
                {peak.label}: {formatCount(peak.points)} pts
              </span>
              <span className="whitespace-nowrap text-label-sm text-background/70">
                {peak.cardsMastered != null
                  ? `${peak.cardsMastered} cards mastered`
                  : `${peak.questions} questions answered`}
              </span>
            </div>
          ) : null}
        </div>
        <div className="flex shrink-0 flex-col justify-between py-xs text-label-sm text-text-subtle">
          <span>100%</span>
          <span>90%</span>
          <span>80%</span>
          <span>70%</span>
        </div>
      </div>
      <div
        className="grid gap-xs text-center text-label-sm leading-tight text-text-muted"
        style={{ gridTemplateColumns: `repeat(${Math.max(days.length, 1)}, minmax(0, 1fr))` }}
      >
        {days.map((day) => (
          <span key={day.label} className={day.today ? "font-bold text-primary" : undefined}>
            {day.label}
          </span>
        ))}
      </div>
    </div>
  );
}

function OverviewLoadingSkeleton() {
  return (
    <section className="flex w-full min-w-0 flex-col gap-lg" data-testid="overview">
      <div className="flex min-w-0 flex-col justify-between gap-md md:flex-row md:items-center">
        <div className="min-w-0 flex-1 space-y-xs">
          <Skeleton className="h-8 w-72 max-w-full" />
          <Skeleton className="h-5 w-96 max-w-full" />
        </div>
        <Skeleton className="h-[4.5rem] w-full max-w-sm shrink-0 rounded-card" />
      </div>
      <div className="grid grid-cols-1 gap-md sm:grid-cols-2 min-[949px]:grid-cols-4">
        {Array.from({ length: 4 }, (_, index) => (
          <Skeleton key={index} className="h-28 rounded-card" />
        ))}
      </div>
      <div className="grid grid-cols-1 gap-lg min-[949px]:grid-cols-12">
        <div className="flex min-w-0 flex-col gap-md min-[949px]:col-span-8">
          <Skeleton className="h-6 w-48" />
          <Skeleton className="h-36 rounded-card" />
          <Skeleton className="h-36 rounded-card" />
        </div>
        <div className="flex min-w-0 flex-col gap-md min-[949px]:col-span-4">
          <Skeleton className="h-40 rounded-card" />
          <Skeleton className="h-48 rounded-card" />
          <Skeleton className="h-36 rounded-card" />
        </div>
      </div>
      <Skeleton className="h-64 rounded-card" />
      <div className="grid grid-cols-1 gap-lg min-[949px]:grid-cols-2">
        <Skeleton className="h-48 rounded-card" />
        <Skeleton className="h-48 rounded-card" />
      </div>
      <Loader label="Loading overview" className="justify-center py-sm" />
    </section>
  );
}

export function OverviewSection() {
  const router = useRouter();
  const [live, setLive] = useState<LiveOverview | null>(null);
  const [reviewMinutes, setReviewMinutes] = useState<number | null>(null);
  const [subjectsDue, setSubjectsDue] = useState<number | null>(null);
  const [batch, setBatch] = useState<NextBatch | null>(null);
  const [decay, setDecay] = useState<{ name: string; count: number; overdue: number }[] | null>(null);
  const [progressBySubject, setProgressBySubject] = useState<Record<string, SubjectProgress>>({});
  const [upcoming, setUpcoming] = useState<UpcomingTest | null>(null);
  const [range, setRange] = useState<RangeKey>("7");
  const [ask, setAsk] = useState("");
  const [citedOn, setCitedOn] = useState(false);
  const [activityOn, setActivityOn] = useState(false);
  const [activityRows, setActivityRows] = useState<ActivityItem[] | null>(null);
  const [noteAnswer, setNoteAnswer] = useState("");
  const [noteCitations, setNoteCitations] = useState<SearchAnswerCitation[]>([]);
  const [noteLoading, setNoteLoading] = useState(false);
  const [status, setStatus] = useState<"loading" | "ready">("loading");
  const [batchLoading, setBatchLoading] = useState(true);
  const [queueLoading, setQueueLoading] = useState(true);
  const [upcomingLoading, setUpcomingLoading] = useState(true);

  useEffect(() => {
    listFlags()
      .then((body) => {
        setCitedOn(body.flags.cited_answers === true);
        const on = body.flags.activity_feed === true;
        setActivityOn(on);
        if (!on) return;
        listActivity(50)
          .then((page) => setActivityRows(page.items))
          .catch(() => setActivityRows([]));
      })
      .catch(() => {
        setCitedOn(false);
        setActivityOn(false);
      });
  }, []);

  useEffect(() => {
    let cancelled = false;
    setStatus("loading");
    setBatchLoading(true);
    setQueueLoading(true);
    setUpcomingLoading(true);
    const today = new Date();
    const from = iso(addDays(today, -89));
    Promise.allSettled([
      getDashboard(),
      listProfiles(),
      getLearningSettings(),
      getDailyActivity(from, iso(today)),
      listSubjects(),
      listQuestions({ gold: true }),
    ]).then((results) => {
      if (cancelled) return;
      const [dashboard, profiles, settings, activity, subjects, gold] = results;
      const rows = activity.status === "fulfilled" ? activity.value : [];
      const dash = dashboard.status === "fulfilled" ? dashboard.value : null;
      if (dash?.estimated_review_minutes != null) setReviewMinutes(dash.estimated_review_minutes);
      if (dash?.subjects_due != null) setSubjectsDue(dash.subjects_due);
      getDueQueueLoad()
        .then((body) => {
          if (cancelled) return;
          if (Array.isArray(body)) {
            setDecay([]);
            return;
          }
          const groups = new Map<string, { count: number; overdue: number }>();
          for (const item of body.items) {
            const name = item.subject_name || "Subject";
            const row = groups.get(name) ?? { count: 0, overdue: 0 };
            row.count += 1;
            if (item.overdue_days > 0) row.overdue += 1;
            groups.set(name, row);
          }
          setDecay([...groups].map(([name, row]) => ({ name, ...row })));
        })
        .catch(() => {
          if (!cancelled) setDecay([]);
        })
        .finally(() => {
          if (!cancelled) setQueueLoading(false);
        });
      getNextBatch()
        .then((row) => {
          if (!cancelled) setBatch(row);
        })
        .catch(() => {
          if (!cancelled) setBatch(null);
        })
        .finally(() => {
          if (!cancelled) setBatchLoading(false);
        });
      getUpcomingTest()
        .then((row) => {
          if (!cancelled) setUpcoming(row);
        })
        .catch(() => {
          if (!cancelled) setUpcoming(null);
        })
        .finally(() => {
          if (!cancelled) setUpcomingLoading(false);
        });
      if (subjects.status === "fulfilled") {
        Promise.all(
          subjects.value.map(async (subject) => {
            try {
              return [subject.id, await getSubjectProgress(subject.id)] as const;
            } catch {
              return null;
            }
          }),
        ).then((entries) => {
          if (cancelled) return;
          setProgressBySubject(Object.fromEntries(entries.filter((entry) => entry !== null)));
        });
      }
      const thisStart = iso(addDays(today, -6));
      const prevStart = iso(addDays(today, -13));
      const prevEnd = iso(addDays(today, -7));
      const weekly = sumPoints(rows, thisStart, iso(today));
      const previous = sumPoints(rows, prevStart, prevEnd);
      const profile = profiles.status === "fulfilled" ? profiles.value[0] : undefined;
      setLive({
        name: profile?.display_name ?? null,
        due: dash?.due_today ?? null,
        streak: dash?.streak?.current ?? null,
        answered: dash?.today?.answered ?? null,
        goal: dash?.today?.goal ?? null,
        retentionPct:
          settings.status === "fulfilled"
            ? Math.round(settings.value.settings.desired_retention * 100)
            : null,
        weeklyPoints: weekly,
        weeklyDeltaPct: previous > 0 ? Math.round(((weekly - previous) / previous) * 100) : null,
        gold: gold.status === "fulfilled" ? gold.value.length : null,
        goldCount: dash?.gold_count ?? null,
        goldDelta: dash?.gold_delta ?? null,
        knowledge: dash?.knowledge_score ?? null,
        knowledgeDelta: dash?.knowledge_score_delta ?? null,
        mastered: dash?.mastered_count ?? null,
        masteredDelta: dash?.mastered_delta ?? null,
        stabilityPct: dash?.stability_pct ?? null,
        subjects:
          subjects.status === "fulfilled"
            ? subjects.value.map((subject) => ({
                id: subject.id,
                name: subject.name,
                description: subject.description,
              }))
            : [],
        days: buildDays(rows, 7, today),
        activity: rows,
        weak: dash?.weakest_topics ?? [],
      });
      setStatus("ready");
    });
    return () => {
      cancelled = true;
    };
  }, []);

  const chartDays = useMemo(() => {
    if (!live) return buildDays([], 7, new Date());
    if (range === "7") return live.days;
    const count = range === "30" ? 30 : 90;
    return buildDays(live.activity, count, new Date());
  }, [live, range]);

  const liveRetention = Boolean(live?.activity.some((row) => "retention" in row));
  const subjects = live?.subjects ?? [];
  const due = live?.due ?? null;
  const streak = live?.streak ?? null;
  const answered = live?.answered ?? null;
  const goal = live?.goal ?? null;
  const todayPct =
    answered != null && goal != null && goal > 0 ? Math.round((answered / goal) * 100) : 0;

  async function resumeSubject(subjectId: string) {
    const plan = await getResumePlan(subjectId);
    const session = await createSession({
      subject_id: subjectId,
      scope: { source_ids: [], topic_ids: plan.topic_ids },
      grounding_mode: "notes",
      mode: "practice",
    });
    setActiveSessionId(session.id);
    await router.push(`${basePath}/study/session/?id=${session.id}`);
  }

  async function practiceTopic(topic: MasteryRow) {
    if (!topic.subject_id) return;
    const session = await createSession({
      subject_id: topic.subject_id,
      scope: { source_ids: [], topic_ids: [topic.id] },
      grounding_mode: "notes",
      mode: "practice",
    });
    setActiveSessionId(session.id);
    await router.push(`${basePath}/study/session/?id=${session.id}`);
  }

  async function onAsk(event: FormEvent) {
    event.preventDefault();
    const query = ask.trim();
    if (!query) {
      void router.push(`${basePath}/sources/`);
      return;
    }
    if (!citedOn) {
      void router.push(`${basePath}/sources/?q=${encodeURIComponent(query)}`);
      return;
    }
    setNoteLoading(true);
    try {
      const body = await searchAnswer({ question: query });
      setNoteAnswer(body.answer);
      setNoteCitations(body.citations);
    } catch {
      setNoteAnswer("");
      setNoteCitations([]);
    } finally {
      setNoteLoading(false);
    }
  }

  if (status === "loading") {
    return <OverviewLoadingSkeleton />;
  }

  const displayName = live?.name;
  const goldDisplay =
    live?.goldCount != null ? String(live.goldCount) : live?.gold != null ? String(live.gold) : "—";
  const resumeTarget = subjects
    .flatMap((subject) => {
      const progress = progressBySubject[subject.id];
      return progress ? [{ subject, progress }] : [];
    })
    .sort((a, b) => (b.progress.last_studied_at ?? "").localeCompare(a.progress.last_studied_at ?? ""))[0];
  const showBatch = batchLoading || Boolean(batch && (batch.title || batch.reason));
  const showQueue = queueLoading || Boolean(decay && decay.length > 0);
  const showUpcoming = upcomingLoading || Boolean(upcoming && upcoming.exam_on);
  const hasSide = showBatch || showQueue || showUpcoming;
  const weakTopics = (live?.weak ?? []).filter((topic) => topic.recent_accuracy < 0.8);

  return (
    <section className="flex w-full min-w-0 flex-col gap-lg" data-testid="overview">
      <Card className="relative overflow-hidden rounded-card border-primary-border bg-gradient-to-br from-primary-subtle to-surface p-lg shadow-sm">
        <div className="flex min-w-0 flex-col justify-between gap-lg min-[949px]:flex-row min-[949px]:items-center">
          <div className="min-w-0">
            <p className="text-label-md font-semibold uppercase tracking-wide text-primary">Today</p>
            <h1 className="mt-xs text-headline-lg font-bold leading-tight text-foreground">
              {greeting(new Date())}
              {displayName ? `, ${displayName}` : ""}
            </h1>
            <p className="mt-xs max-w-xl text-body-lg text-text-muted">
              {due != null && due > 0 ? (
                <>
                  <strong className="font-semibold text-foreground">{due} cards</strong> are due
                  {subjectsDue != null && subjectsDue > 0 ? (
                    <>
                      {" "}
                      across <strong className="font-semibold text-foreground">{subjectsDue} subjects</strong>
                    </>
                  ) : null}
                  {reviewMinutes != null ? <> — about {reviewMinutes} min.</> : "."}
                </>
              ) : due === 0 ? (
                <>You&apos;re all caught up — nothing is due today.</>
              ) : (
                <>Today&apos;s schedule is unavailable.</>
              )}
            </p>
            <div className="mt-md flex flex-wrap items-center gap-sm">
              {due != null && due > 0 ? (
                <Button
                  variant="primary"
                  className="min-h-11 px-md"
                  data-testid="overview-primary-cta"
                  onClick={() => router.push(`${basePath}/study/?mode=review_due`)}
                >
                  <Icon name="play_arrow" size="sm" />
                  Review {due} due cards
                </Button>
              ) : resumeTarget ? (
                <Button
                  variant="primary"
                  className="min-h-11 px-md"
                  data-testid="overview-primary-cta"
                  onClick={() => void resumeSubject(resumeTarget.subject.id)}
                >
                  <Icon name="arrow_forward" size="sm" />
                  Continue {resumeTarget.subject.name}
                </Button>
              ) : subjects.length === 0 ? (
                <Button
                  variant="primary"
                  className="min-h-11 px-md"
                  data-testid="overview-primary-cta"
                  onClick={() => router.push(`${basePath}/subjects/new/`)}
                >
                  <Icon name="add" size="sm" />
                  Add your first subject
                </Button>
              ) : null}
              {due != null && due > 0 && resumeTarget ? (
                <Button
                  variant="secondary"
                  className="min-h-11 px-md"
                  onClick={() => void resumeSubject(resumeTarget.subject.id)}
                >
                  Continue {resumeTarget.subject.name}
                </Button>
              ) : null}
            </div>
          </div>
          <div className="flex shrink-0 items-stretch gap-md rounded-card border border-border bg-surface p-md shadow-sm">
            <div className="flex items-center gap-sm">
              <span className="inline-flex h-11 w-11 items-center justify-center rounded-full border border-status-review-border bg-status-review-bg text-status-review">
                <Icon name="local_fire_department" />
              </span>
              <span className="flex flex-col">
                <span className="text-headline-sm font-bold leading-tight text-foreground">
                  {streak != null ? streak : "—"}
                </span>
                <span className="text-label-md leading-tight text-text-muted">day streak</span>
              </span>
            </div>
            <span className="w-px bg-border" />
            <div className="flex items-center gap-sm">
              <DayRing pct={todayPct} />
              <span className="flex flex-col">
                <span className="text-headline-sm font-bold leading-tight text-foreground">
                  {answered != null && goal != null ? `${answered}/${goal}` : "—"}
                </span>
                <span className="text-label-md leading-tight text-text-muted">cards today</span>
              </span>
            </div>
          </div>
        </div>
      </Card>

      <div className="grid grid-cols-1 gap-md sm:grid-cols-2 min-[949px]:grid-cols-4">
        <Metric
          label="Reviews Due"
          value={dash(due)}
          delta={
            live?.retentionPct != null ? <span>{live.retentionPct}% target</span> : undefined
          }
          detail={reviewMinutes != null ? `${reviewMinutes} min estimated` : "—"}
        />
        <Metric
          label="Questions Mastered"
          value={dash(live?.mastered)}
          delta={
            live?.masteredDelta != null ? (
              <>
                <Icon name="trending_up" size="sm" />
                <span>
                  {live.masteredDelta >= 0 ? "+" : ""}
                  {live.masteredDelta}
                </span>
              </>
            ) : undefined
          }
          detail={live?.stabilityPct != null ? `${live.stabilityPct}% stability` : "—"}
        />
        <Metric
          label="Weekly Points"
          value={live ? formatCount(live.weeklyPoints) : "—"}
          deltaTone="review"
          delta={
            live?.weeklyDeltaPct != null ? (
              <>
                <Icon name="bolt" size="sm" />
                <span>
                  {live.weeklyDeltaPct > 0 ? "+" : ""}
                  {live.weeklyDeltaPct}% vs last week
                </span>
              </>
            ) : undefined
          }
          detail="Earned across active sessions"
        />
        <Metric
          label="Key questions"
          value={goldDisplay}
          deltaTone="review"
          delta={
            live?.goldDelta != null ? (
              <>
                <Icon name="star" size="sm" />
                <span>
                  {live.goldDelta >= 0 ? "+" : ""}
                  {live.goldDelta} this week
                </span>
              </>
            ) : undefined
          }
          detail="Pinned high-yield questions"
        />
      </div>

      <div className="grid grid-cols-1 gap-lg min-[949px]:grid-cols-12">
        <div className={`flex min-w-0 flex-col gap-md ${hasSide ? "min-[949px]:col-span-8" : "min-[949px]:col-span-12"}`}>
          <div className="flex items-center justify-between gap-sm">
            <div className="flex items-center gap-sm">
              <h2 className="text-headline-sm font-bold text-foreground">Continue studying</h2>
              {subjects.length > 0 ? <Badge label={`${subjects.length} active`} /> : null}
            </div>
            <Button variant="quiet" className="min-h-11 px-sm" onClick={() => router.push(`${basePath}/subjects/`)}>
              All subjects
              <Icon name="chevron_right" size="sm" />
            </Button>
          </div>
          {subjects.length === 0 ? (
            <div className="flex flex-col gap-sm">
              <EmptyState title="No subjects" message="Add a subject to continue studying." />
              <Button variant="primary" className="self-start" onClick={() => router.push(`${basePath}/subjects/new/`)}>
                Add a subject
              </Button>
            </div>
          ) : (
            <div className={`grid grid-cols-1 gap-md ${hasSide ? "" : "min-[949px]:grid-cols-2"}`}>
              {subjects.map((subject, index) => {
              const progress = progressBySubject[subject.id];
              const dot = SUBJECT_DOTS[index % SUBJECT_DOTS.length];
              const subtitle = progress?.chapter_title ?? subject.description;
              return (
                <Card key={subject.id} className="rounded-card p-md shadow-sm">
                  <div className="flex flex-col justify-between gap-sm md:flex-row md:items-start">
                    <div className="min-w-0">
                      <div className="flex flex-wrap items-center gap-sm">
                        <span className={`h-sm w-sm shrink-0 rounded-full ${dotClass[dot]}`} />
                        <h3 className="text-body-lg font-bold text-foreground">{subject.name}</h3>
                        {progress?.chapter_title ? (
                          <Badge label={progress.chapter_title} tone="stable" className="rounded-md" />
                        ) : null}
                      </div>
                      {subtitle ? (
                        <p className="mt-xs truncate text-body-sm text-text-muted">{subtitle}</p>
                      ) : null}
                    </div>
                    {progress ? (
                      <Button
                        variant="secondary"
                        className="min-h-8 shrink-0 px-sm py-0 text-body-sm max-md:min-h-11"
                        onClick={() => void resumeSubject(subject.id)}
                      >
                        Resume
                        <Icon name="arrow_forward" size="sm" />
                      </Button>
                    ) : (
                      <SoonButton
                        variant="secondary"
                        className="min-h-8 shrink-0 px-sm py-0 text-body-sm disabled:opacity-100 max-md:min-h-11"
                      >
                        Resume
                        <Icon name="arrow_forward" size="sm" />
                      </SoonButton>
                    )}
                  </div>
                  {progress ? (
                    <div className="mt-sm space-y-xs border-t border-border pt-sm">
                      <div className="flex items-center justify-between text-label-sm">
                        <span className="font-medium text-text-muted">Syllabus Completion</span>
                        <span className="font-bold text-foreground">{progress.completion_pct}%</span>
                      </div>
                      <Meter value={progress.completion_pct} tone={dot} />
                      <div className="flex flex-col justify-between gap-xs text-label-sm text-text-muted md:flex-row md:items-center">
                        <div className="flex flex-wrap items-center gap-md">
                          {progress.card_count > 0 ? (
                            <span className="inline-flex items-center gap-xs">
                              <Icon name="style" size="sm" />
                              {progress.mastered_count} / {progress.card_count} cards
                            </span>
                          ) : null}
                          {progress.note_count > 0 ? (
                            <span className="inline-flex items-center gap-xs">
                              <Icon name="description" size="sm" />
                              {progress.note_count} notes
                            </span>
                          ) : null}
                        </div>
                        <span>
                          {progress.last_studied_at ? progress.last_studied_at.slice(0, 10) : "—"}
                        </span>
                      </div>
                    </div>
                  ) : null}
                </Card>
              );
              })}
            </div>
          )}
        </div>

        {hasSide ? (
        <div className="flex min-w-0 flex-col gap-md min-[949px]:col-span-4">
          {showBatch ? (
          <Card className="rounded-card border-primary-border bg-primary-subtle p-md shadow-sm">
            <div className="flex items-center justify-between text-label-sm font-semibold uppercase tracking-wide text-primary">
              <span>Next recommended batch</span>
              {batch && !batchLoading ? <span>{batch.estimated_minutes} min</span> : null}
            </div>
            {batchLoading ? (
              <div className="mt-sm space-y-xs">
                <Skeleton className="h-6 w-full" />
                <Skeleton className="h-4 w-3/4" />
              </div>
            ) : batch && (batch.title || batch.reason) ? (
              <>
                <h3 className="mt-sm text-headline-sm font-bold text-foreground">
                  {batch.title ?? "Recommended review"}
                </h3>
                {batch.reason ? <p className="mt-xs text-body-sm text-text-muted">{batch.reason}</p> : null}
                <SoonButton
                  variant="primary"
                  className="mt-sm min-h-8 w-full px-sm py-0 text-body-sm disabled:opacity-100 max-md:min-h-11"
                >
                  <Icon name="bolt" size="sm" />
                  Start batch
                </SoonButton>
              </>
            ) : null}
          </Card>
          ) : null}

          {showQueue ? (
          <Card className="rounded-card p-md shadow-sm">
            <p className="text-label-sm font-semibold uppercase tracking-wide text-text-muted">
              Queued by retention decay
            </p>
            {queueLoading ? (
              <div className="mt-sm flex flex-col gap-xs">
                <Skeleton className="h-12 w-full rounded-md" />
                <Skeleton className="h-12 w-full rounded-md" />
              </div>
            ) : decay && decay.length > 0 ? (
              <div className="mt-sm flex flex-col gap-xs">
                {decay.map((row) => (
                  <div key={row.name} className="flex items-center justify-between gap-sm rounded-md p-sm">
                    <div className="flex min-w-0 items-center gap-sm">
                      <span className={`h-sm w-sm shrink-0 rounded-full ${dotClass["primary"]}`} />
                      <span className="min-w-0">
                        <span className="block truncate text-body-sm font-semibold text-foreground">{row.name}</span>
                        <span className="block text-label-sm text-text-muted">{row.count} due</span>
                      </span>
                    </div>
                    <span className="flex items-center gap-sm">
                      {row.overdue > 0 ? (
                        <Badge label={`${row.overdue} overdue`} tone="weak" className="rounded-md" />
                      ) : null}
                      <span className="text-body-md font-bold text-foreground">{row.count}</span>
                    </span>
                  </div>
                ))}
              </div>
            ) : null}
            {due != null && due > 0 ? (
              <div className="mt-sm border-t border-border pt-sm">
                <Button
                  variant="secondary"
                  className="min-h-8 w-full px-sm py-0 text-body-sm max-md:min-h-11"
                  onClick={() => router.push(`${basePath}/study/?mode=review_due`)}
                >
                  <Icon name="play_arrow" size="sm" />
                  Review all {due} due cards
                </Button>
              </div>
            ) : null}
          </Card>
          ) : null}

          {showUpcoming ? (
          <Card className="rounded-card p-md shadow-sm">
            <div className="flex items-center justify-between gap-sm">
              <span className="inline-flex items-center gap-xs text-label-sm font-semibold uppercase tracking-wide text-text-muted">
                <Icon name="assignment_turned_in" size="sm" className="text-primary" />
                Upcoming Final Test
              </span>
              {upcoming && !upcomingLoading && upcoming.days_until != null ? (
                <Badge label={`${upcoming.days_until} days`} tone="stable" className="rounded-md" />
              ) : null}
            </div>
            {upcomingLoading ? (
              <div className="mt-sm space-y-xs">
                <Skeleton className="h-5 w-full" />
                <Skeleton className="h-3 w-2/3" />
              </div>
            ) : upcoming && upcoming.exam_on ? (
              <>
                <div className="mt-sm flex items-baseline justify-between gap-sm">
                  <h3 className="text-body-md font-bold text-foreground">{upcoming.exam_on}</h3>
                  <span className="text-body-md font-bold text-primary">{upcoming.readiness}%</span>
                </div>
                <p className="mt-xs text-label-sm text-text-muted">
                  Target {upcoming.target}% · {upcoming.band}
                </p>
                <div className="mt-sm">
                  <Meter value={upcoming.readiness} tone="primary" />
                </div>
                <div className="mt-sm flex items-center justify-between text-label-sm">
                  <span className="text-text-muted">{upcoming.readiness}% readiness</span>
                  <SoonButton variant="quiet" className="min-h-11 px-sm disabled:opacity-100">
                    Configure test
                    <Icon name="chevron_right" size="sm" />
                  </SoonButton>
                </div>
              </>
            ) : null}
          </Card>
          ) : null}
        </div>
        ) : null}
      </div>

      <Card className="min-w-0 rounded-card p-lg shadow-sm">
        <div className="flex flex-col justify-between gap-sm md:flex-row md:items-center">
          <div>
            <div className="flex flex-wrap items-center gap-sm">
              <h2 className="text-headline-sm font-bold text-foreground">Knowledge Progress & Points Earned</h2>
              <Badge label="FSRS" />
            </div>
            <p className="mt-xs text-body-sm text-text-muted">
              Memory index retention tracking vs daily question volume
            </p>
          </div>
          <div className="flex flex-wrap gap-xs rounded-md border border-border bg-surface-dim p-xs">
            {(["7", "30", "90"] as RangeKey[]).map((key) => (
              <FilterChip
                key={key}
                label={`${key}d`}
                selected={range === key}
                onClick={() => setRange(key)}
                className="min-h-11 rounded-md px-sm"
              />
            ))}
          </div>
        </div>
        <div className="mt-md overflow-x-auto">
          <div style={{ minWidth: chartDays.length > 7 ? chartDays.length * 48 : undefined }}>
            <PointsChart days={chartDays} liveRetention={liveRetention} />
          </div>
        </div>
        <div className="mt-sm flex flex-wrap items-center gap-md text-label-sm text-text-muted">
          <span className="inline-flex items-center gap-xs">
            <span className="h-sm w-sm rounded-sm bg-primary" />
            Daily points
          </span>
          <span className="inline-flex items-center gap-xs">
            <span className="h-px w-md bg-primary" />
            FSRS Retention ({live?.retentionPct != null ? `${live.retentionPct}%` : "—"})
          </span>
          {chartDays.some((day) => day.today) ? (
            <span className="inline-flex items-center gap-xs rounded-md border border-primary-border bg-primary-subtle px-sm py-xs font-semibold text-primary">
              <span className="h-sm w-sm rounded-full bg-primary" />
              Today (in progress)
            </span>
          ) : null}
        </div>
      </Card>

      <div className="grid grid-cols-1 gap-lg min-[949px]:grid-cols-2">
        <div className="flex min-w-0 flex-col gap-md">
          <Card className="rounded-card p-md shadow-sm">
            <div className="flex items-center justify-between gap-sm">
              <div className="flex items-center gap-sm">
                <span className="inline-flex h-logo w-logo items-center justify-center rounded-md bg-primary-subtle text-primary">
                  <Icon name="chat" size="sm" />
                </span>
                <h3 className="text-body-md font-bold text-foreground">Ask your notes</h3>
              </div>
              <span className="text-label-sm text-text-muted">Semantic search</span>
            </div>
            <form className="mt-sm flex items-end gap-sm" onSubmit={onAsk}>
              <div className="min-w-0 flex-1">
                <SearchInput
                  label="Ask a question about your notes"
                  labelHidden
                  value={ask}
                  placeholder="Ask a question about your notes…"
                  onChange={(event) => setAsk(event.target.value)}
                />
              </div>
              <Button type="submit" variant="secondary" className="shrink-0">
                <Icon name="search" size="sm" />
                Search
              </Button>
            </form>
            {citedOn && noteLoading ? (
              <p className="mt-sm text-body-sm text-text-muted">Searching notes…</p>
            ) : null}
            {citedOn && noteAnswer ? (
              <div className="mt-sm flex flex-col gap-sm rounded-md bg-muted/50 p-sm">
                <p className="text-body-sm text-foreground">{noteAnswer}</p>
                {noteCitations.length ? (
                  <ul className="flex flex-col gap-xs text-label-sm text-text-muted">
                    {noteCitations.map((row, index) => (
                      <li key={row.hit_id}>
                        [{index + 1}] {row.quote}
                      </li>
                    ))}
                  </ul>
                ) : null}
              </div>
            ) : null}
          </Card>

          <Card className="rounded-card p-md shadow-sm">
            <div className="flex items-center justify-between gap-sm">
              <div className="flex items-center gap-sm">
                <h2 className="text-headline-sm font-bold text-foreground">Recent activity</h2>
                <Icon name="history" size="sm" className="text-text-subtle" />
              </div>
            </div>
            <div className="mt-md flex flex-col gap-md">
              {!activityOn ? (
                <p className="text-body-sm text-text-muted">Activity feed is not enabled.</p>
              ) : activityRows == null ? (
                <Loader label="Loading activity" />
              ) : activityRows.length === 0 ? (
                <EmptyState title="No activity" message="Recent study events will appear here." />
              ) : (
                activityRows.map((row) => {
                  const visual = activityVisual(row.kind);
                  return (
                    <div key={`${row.kind}-${row.occurred_at}-${row.title}`} className="flex items-start gap-sm">
                      <span
                        className={`inline-flex h-logo w-logo shrink-0 items-center justify-center rounded-md border ${
                          visual.iconTone === "review"
                            ? "border-status-review-border bg-status-review-bg text-status-review"
                            : "border-primary-border bg-primary-subtle text-primary"
                        }`}
                      >
                        <Icon name={visual.icon} size="sm" />
                      </span>
                      <div className="min-w-0 flex-1">
                        <div className="flex items-start justify-between gap-sm">
                          <span className="min-w-0 truncate text-body-sm font-semibold text-foreground">{row.title}</span>
                          <span className="shrink-0 text-label-sm text-text-muted">{formatWhen(row.occurred_at)}</span>
                        </div>
                        <p className="text-label-sm text-text-muted">{row.detail}</p>
                      </div>
                    </div>
                  );
                })
              )}
            </div>
          </Card>
        </div>

        <Card className="min-w-0 rounded-card p-md shadow-sm">
          <div className="flex flex-wrap items-center gap-sm">
            <h2 className="text-headline-sm font-bold text-foreground">Weak topics</h2>
            <Badge label="Needs attention" tone="review" className="rounded-md" />
            <span className="text-label-sm text-text-muted">Pre-test review</span>
          </div>
          <p className="mt-xs text-body-sm text-text-muted">Gaps identified before upcoming final tests</p>
          <div className="mt-md flex flex-col gap-md">
            {weakTopics.length > 0 ? (
              weakTopics.map((topic) => (
                <div key={topic.id} className="flex items-start justify-between gap-sm border-b border-border pb-sm">
                  <div className="min-w-0">
                    <p className="text-body-md font-semibold text-foreground">{topic.label}</p>
                    <p className="text-label-sm text-text-muted">{topic.kind}</p>
                    <Badge
                      className="mt-xs rounded-md"
                      tone={topic.recent_accuracy < 0.6 ? "weak" : "review"}
                      label={`${Math.round(topic.recent_accuracy * 100)}% Accuracy`}
                    />
                  </div>
                  <Button variant="secondary" className="shrink-0" onClick={() => void practiceTopic(topic)}>
                    Practice
                  </Button>
                </div>
              ))
            ) : (
              <EmptyState title="No weak topics" message="Weak areas will show up after you answer questions." />
            )}
          </div>
          {weakTopics.length > 0 ? (
            <p className="mt-sm text-right text-label-sm text-text-muted">{weakTopics.length} topics flagged</p>
          ) : null}
          <p className="text-right text-label-sm text-text-subtle">Calculated from recent quiz responses</p>
        </Card>
      </div>
    </section>
  );
}
