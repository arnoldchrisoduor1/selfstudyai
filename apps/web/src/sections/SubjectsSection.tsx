import { useEffect, useMemo, useState, type ReactNode } from "react";
import { useRouter } from "next/router";

import { Badge } from "@self-study/ui/Badge";
import { Button } from "@self-study/ui/Button";
import { Card } from "@self-study/ui/Card";
import { EmptyState } from "@self-study/ui/EmptyState";
import { ErrorState } from "@self-study/ui/ErrorState";
import { FilterChip } from "@self-study/ui/FilterChip";
import { Icon } from "@self-study/ui/Icon";
import { Modal } from "@self-study/ui/Modal";
import { PageHeader } from "@self-study/ui/PageHeader";
import { SearchInput } from "@self-study/ui/SearchInput";
import { Skeleton } from "@self-study/ui/Skeleton";
import { useToast } from "@self-study/ui/useToast";

import { useSubjects } from "@/hooks/useSubjects";
import { setActiveSessionId } from "@/lib/active-session";
import {
  createSession,
  downloadDeck,
  getDashboard,
  getDueQueue,
  getQuestionSettings,
  getSyllabus,
  listFlags,
  listImports,
  listQuestions,
  listSources,
  listTests,
  listTopics,
  type ImportItem,
  type Subject,
  type Syllabus,
  type SyllabusModule,
  type Topic,
} from "@/lib/api-client";
import { basePath } from "@/lib/nav";

type SubjectBar = "primary" | "secondary" | "review";
type ModuleTone = "strong" | "stable" | "review" | "neutral";

interface SubjectFacts {
  cards: number;
  sources: number;
  due: number;
  topics: Topic[];
}

interface LiveTotals {
  cards: number;
  sources: number;
  tests: number;
  gold: number;
  due: number;
  facts: Record<string, SubjectFacts>;
}

interface ModuleRow {
  title: string;
  score?: string;
  tone: ModuleTone;
}

const barClass: Record<SubjectBar, string> = {
  primary: "bg-primary",
  secondary: "bg-secondary",
  review: "bg-status-review",
};

const masteryClass: Record<SubjectBar, string> = {
  primary: "text-primary",
  secondary: "text-secondary",
  review: "text-status-review",
};

const toneBadge: Record<ModuleTone, "strong" | "stable" | "review" | "neutral"> = {
  strong: "strong",
  stable: "stable",
  review: "review",
  neutral: "neutral",
};

function initials(name: string): string {
  const parts = name.split(/\s+/).filter(Boolean);
  if (parts.length === 0) return "S";
  if (parts.length === 1) return parts[0].slice(0, 2).toUpperCase();
  return `${parts[0][0] ?? ""}${parts[1][0] ?? ""}`.toUpperCase();
}

function masteryBar(pct: number | undefined): SubjectBar {
  if (pct == null) return "primary";
  if (pct >= 80) return "primary";
  if (pct >= 50) return "secondary";
  return "review";
}

function moduleTone(status: string): ModuleTone {
  if (status === "strong") return "strong";
  if (status === "stable") return "stable";
  if (status === "review") return "review";
  return "neutral";
}

function syllabusModules(modules: SyllabusModule[], expanded: boolean): ModuleRow[] {
  const slice = expanded ? modules : modules.slice(0, 3);
  return slice.map((topic) => ({
    title: topic.title,
    score: `${topic.mastery_pct}%`,
    tone: moduleTone(topic.status),
  }));
}

function topicModules(topics: Topic[]): ModuleRow[] {
  return topics.slice(0, 3).map((topic) => ({
    title: topic.title,
    tone: "neutral",
  }));
}

function Meter({ value, tone }: { value: number; tone: SubjectBar }) {
  const width = Math.max(0, Math.min(100, value));
  return (
    <div className="h-sm w-full overflow-hidden rounded-full bg-surface-dim">
      <div className={`h-full rounded-full ${barClass[tone]}`} style={{ width: `${width}%` }} />
    </div>
  );
}

function Stat({
  label,
  value,
  loading,
  children,
}: {
  label: string;
  value: string;
  loading?: boolean;
  children: ReactNode;
}) {
  return (
    <Card className="flex min-w-0 flex-col justify-between rounded-lg p-md shadow-sm">
      <div className="flex items-start justify-between gap-sm">
        <span className="text-label-sm font-semibold uppercase tracking-wide text-text-muted">{label}</span>
      </div>
      {loading ? (
        <Skeleton className="mt-sm h-9 w-24" />
      ) : (
        <p className="mt-sm text-headline-md font-bold leading-none text-foreground">{value}</p>
      )}
      <div className="mt-sm text-label-sm text-text-muted">{loading ? <Skeleton className="h-4 w-full max-w-48" /> : children}</div>
    </Card>
  );
}

function SubjectsPageSkeleton() {
  return (
    <section className="flex w-full min-w-0 flex-col gap-lg" data-testid="subjects">
      <Skeleton className="h-11 w-full max-w-xl" />
      <div className="grid grid-cols-1 gap-md sm:grid-cols-2 min-[1138px]:grid-cols-4">
        {Array.from({ length: 4 }).map((_, index) => (
          <Skeleton key={index} className="h-32 rounded-lg" />
        ))}
      </div>
      <Skeleton className="h-10 w-full max-w-2xl" />
      <div className="grid grid-cols-1 gap-lg min-[1138px]:grid-cols-3">
        {Array.from({ length: 3 }).map((_, index) => (
          <Skeleton key={index} className="h-96 rounded-lg" />
        ))}
      </div>
    </section>
  );
}

export function SubjectsSection() {
  const router = useRouter();
  const { push } = useToast();
  const { rows, status, reload, deleteSubject } = useSubjects();
  const [pending, setPending] = useState<Subject | null>(null);
  const [query, setQuery] = useState("");
  const [layout, setLayout] = useState<"grid" | "list">("grid");
  const [menuId, setMenuId] = useState<string | null>(null);
  const [startingId, setStartingId] = useState<string | null>(null);
  const [live, setLive] = useState<LiveTotals | null>(null);
  const [liveLoading, setLiveLoading] = useState(true);
  const [reviewMinutes, setReviewMinutes] = useState<number | null>(null);
  const [importsOn, setImportsOn] = useState(false);
  const [deckOn, setDeckOn] = useState(false);
  const [syllabi, setSyllabi] = useState<Record<string, Syllabus>>({});
  const [openSyllabus, setOpenSyllabus] = useState<string | null>(null);
  const [imports, setImports] = useState<ImportItem[] | null>(null);
  const [historyOpen, setHistoryOpen] = useState(false);
  const [category, setCategory] = useState("all");
  const [sortUrgency, setSortUrgency] = useState(false);

  useEffect(() => {
    if (status !== "ready") {
      setLiveLoading(status === "loading");
      setLive(null);
      return;
    }
    let cancelled = false;
    setLiveLoading(true);
    Promise.allSettled([
      listSources(),
      listQuestions({}),
      listQuestions({ gold: true }),
      listTests(),
      getDashboard(),
      Promise.all(rows.map((subject) => getDueQueue(subject.id).then((items) => [subject.id, items.length] as const))),
    ]).then(async (results) => {
      if (cancelled) return;
      const [sourcesResult, questionsResult, goldResult, testsResult, dashboardResult, dueResult] = results;
      const sources = sourcesResult.status === "fulfilled" ? sourcesResult.value : [];
      const questions = questionsResult.status === "fulfilled" ? questionsResult.value : [];
      const facts: Record<string, SubjectFacts> = {};
      for (const subject of rows) {
        facts[subject.id] = { cards: 0, sources: 0, due: 0, topics: [] };
      }
      for (const source of sources) {
        const bucket = facts[source.subject_id];
        if (bucket) bucket.sources += 1;
      }
      for (const question of questions) {
        const bucket = facts[question.subject_id];
        if (bucket) bucket.cards += 1;
      }
      if (dueResult.status === "fulfilled") {
        for (const [id, count] of dueResult.value) {
          if (facts[id]) facts[id].due = count;
        }
      }
      const topicLists = await Promise.allSettled(sources.map((source) => listTopics(source.id)));
      topicLists.forEach((result, index) => {
        if (result.status !== "fulfilled") return;
        const bucket = facts[sources[index].subject_id];
        if (bucket) bucket.topics.push(...result.value);
      });
      if (cancelled) return;
      setLive({
        cards: questions.length,
        sources: sources.length,
        tests: testsResult.status === "fulfilled" ? testsResult.value.length : 0,
        gold: goldResult.status === "fulfilled" ? goldResult.value.length : 0,
        due: dashboardResult.status === "fulfilled" ? dashboardResult.value.due_today : 0,
        facts,
      });
      if (dashboardResult.status === "fulfilled" && dashboardResult.value.estimated_review_minutes != null) {
        setReviewMinutes(dashboardResult.value.estimated_review_minutes);
      } else {
        setReviewMinutes(null);
      }
      setLiveLoading(false);
    });
    return () => {
      cancelled = true;
    };
  }, [rows, status]);

  useEffect(() => {
    let cancelled = false;
    listFlags()
      .then(async (body) => {
        if (cancelled) return;
        const on = Boolean(body.flags.import_history);
        setImportsOn(on);
        setDeckOn(body.flags.deck_export === true);
        if (body.flags.curriculum === true) {
          const pages = await Promise.all(
            rows.map(async (subject) => {
              try {
                return [subject.id, await getSyllabus(subject.id)] as const;
              } catch {
                return null;
              }
            }),
          );
          if (!cancelled) {
            setSyllabi(Object.fromEntries(pages.filter((page) => page !== null)));
          }
        } else {
          setSyllabi({});
        }
        if (!on) return;
        return listImports().then((page) => {
          if (!cancelled) setImports(page.items);
        });
      })
      .catch(() => {
        if (!cancelled) setImportsOn(false);
      });
    return () => {
      cancelled = true;
    };
  }, [rows]);

  const categories = useMemo(() => {
    const counts = new Map<string, number>();
    for (const subject of rows) {
      if (!subject.category) continue;
      counts.set(subject.category, (counts.get(subject.category) ?? 0) + 1);
    }
    return [...counts.entries()];
  }, [rows]);

  const visible = useMemo(() => {
    const needle = query.trim().toLowerCase();
    let next = rows.filter((subject) => {
      if (category !== "all" && subject.category !== category) return false;
      if (!needle) return true;
      const haystack = `${subject.name} ${subject.description ?? ""} ${subject.category ?? ""}`.toLowerCase();
      return haystack.includes(needle);
    });
    if (sortUrgency) {
      next = [...next].sort((left, right) => {
        const leftDue = live?.facts[left.id]?.due ?? left.due_count ?? 0;
        const rightDue = live?.facts[right.id]?.due ?? right.due_count ?? 0;
        return rightDue - leftDue;
      });
    }
    return next;
  }, [category, live, query, rows, sortUrgency]);

  const dueTotal = live ? Object.values(live.facts).reduce((sum, fact) => sum + fact.due, 0) : 0;
  const masteryRows = rows.filter((subject) => subject.mastery_pct != null);
  const masteryAverage = masteryRows.length
    ? Math.round(masteryRows.reduce((sum, subject) => sum + (subject.mastery_pct ?? 0), 0) / masteryRows.length)
    : null;
  const masteryDelta = masteryRows.length
    ? Math.round(masteryRows.reduce((sum, subject) => sum + (subject.mastery_delta ?? 0), 0) / masteryRows.length)
    : null;
  const goldRows = rows.filter((subject) => subject.gold_accuracy != null);
  const goldAccuracy = goldRows.length
    ? goldRows.reduce((sum, subject) => sum + (subject.gold_accuracy ?? 0), 0) / goldRows.length
    : null;
  const busiest = useMemo(() => {
    if (!live) return null;
    let best: { name: string; due: number } | null = null;
    for (const subject of rows) {
      const due = live.facts[subject.id]?.due ?? 0;
      if (!best || due > best.due) best = { name: subject.name, due };
    }
    return best && best.due > 0 ? best : null;
  }, [live, rows]);

  async function confirmDelete() {
    if (!pending) return;
    try {
      await deleteSubject(pending.id);
      setPending(null);
      reload();
    } catch {
      push("Could not delete subject", "error");
    }
  }

  async function studyNow(subjectId: string) {
    setStartingId(subjectId);
    try {
      const settings = await getQuestionSettings();
      const session = await createSession({
        subject_id: subjectId,
        scope: { source_ids: [], topic_ids: [] },
        grounding_mode: settings.default_grounding_mode,
        burst_size: settings.default_burst_size,
        mode: "review_due",
      });
      setActiveSessionId(session.id);
      await router.push(`${basePath}/study/session/?id=${session.id}`);
    } catch {
      push("Could not start session", "error");
    } finally {
      setStartingId(null);
    }
  }

  if (status === "loading") {
    return <SubjectsPageSkeleton />;
  }

  if (status === "error") {
    return (
      <section className="flex w-full min-w-0 flex-col gap-lg" data-testid="subjects">
        <ErrorState title="Subjects unavailable" message="The API did not respond." onRetry={reload} />
      </section>
    );
  }

  return (
    <section className="flex w-full min-w-0 flex-col gap-lg" data-testid="subjects">
      <PageHeader
        title="Subjects & Curricula"
        description="Structured study paths based on your uploaded course materials and notes."
        actions={
          <>
            <div className="min-w-0 md:w-64">
              <SearchInput
                label="Filter subjects or topics"
                labelHidden
                value={query}
                placeholder="Filter subjects or topics..."
                onChange={(event) => setQuery(event.target.value)}
              />
            </div>
            <div className="flex items-center gap-xs">
              <Button
                variant={layout === "grid" ? "secondary" : "quiet"}
                className="min-h-11 min-w-11 px-sm"
                aria-pressed={layout === "grid"}
                onClick={() => setLayout("grid")}
              >
                <Icon name="grid_view" size="sm" />
                <span className="sr-only">Grid</span>
              </Button>
              <Button
                variant={layout === "list" ? "secondary" : "quiet"}
                className="min-h-11 min-w-11 px-sm"
                aria-pressed={layout === "list"}
                onClick={() => setLayout("list")}
              >
                <Icon name="view_agenda" size="sm" />
                <span className="sr-only">List</span>
              </Button>
            </div>
            <Button onClick={() => router.push(`${basePath}/subjects/new/`)}>
              <Icon name="add" size="sm" />
              New Subject
            </Button>
          </>
        }
      />

      <div className="grid grid-cols-1 gap-md sm:grid-cols-2 min-[1138px]:grid-cols-4">
        <Stat
          label="Total Mastery Coverage"
          loading={liveLoading}
          value={masteryAverage == null ? "—" : `${masteryAverage}%`}
        >
          {masteryAverage != null ? (
            <>
              {masteryDelta != null ? (
                <span className="font-semibold text-primary">
                  {`${masteryDelta >= 0 ? "+" : ""}${masteryDelta} pts`}
                </span>
              ) : null}
              <p>
                Average across {masteryRows.length} subject{masteryRows.length === 1 ? "" : "s"} with mastery data
              </p>
              <Meter value={masteryAverage} tone="primary" />
            </>
          ) : (
            <p>No mastery data yet.</p>
          )}
        </Stat>
        <Stat label="Study materials" loading={liveLoading} value={live ? String(live.cards) : "—"}>
          <p>Cards in workspace</p>
          {live ? (
            <p>
              {live.sources} documents · {live.tests} quizzes
            </p>
          ) : null}
        </Stat>
        <Stat label="Due today" loading={liveLoading} value={live ? String(dueTotal) : "—"}>
          <p>Reviews due across subjects</p>
          {busiest ? (
            <p>
              {busiest.name}{" "}
              <Badge label={`${busiest.due} due`} tone="weak" className="rounded-md" />
            </p>
          ) : live && !liveLoading ? (
            <p>Nothing due right now.</p>
          ) : null}
          {reviewMinutes != null ? <p>About {reviewMinutes} min to clear today&apos;s queue</p> : null}
        </Stat>
        <Stat label="Gold questions" loading={liveLoading} value={live ? String(live.gold) : "—"}>
          <p>High-yield cards marked gold</p>
          {goldAccuracy != null ? (
            <p className="font-semibold text-status-strong">{Math.round(goldAccuracy * 100)}% accuracy</p>
          ) : live && !liveLoading ? (
            <p>No gold accuracy data yet.</p>
          ) : null}
        </Stat>
      </div>

      <div className="flex min-w-0 flex-col justify-between gap-sm md:flex-row md:items-center">
        <div className="flex flex-wrap gap-xs">
          <FilterChip label={`All Subjects (${rows.length})`} selected={category === "all"} onClick={() => setCategory("all")} />
          {categories.map(([label, count]) => (
            <FilterChip
              key={label}
              label={`${label} (${count})`}
              selected={category === label}
              onClick={() => setCategory(label)}
            />
          ))}
        </div>
        <Button
          variant="quiet"
          className="min-h-11 whitespace-nowrap px-sm"
          disabled={liveLoading}
          onClick={() => setSortUrgency((current) => !current)}
        >
          Sort by: Review Urgency
          <Icon name="expand_more" size="sm" />
        </Button>
      </div>

      {rows.length === 0 ? (
        <div className="flex flex-col gap-md">
          <EmptyState
            title="No subjects yet"
            message="Create a subject, then upload course materials to build a curriculum."
          />
          <Button onClick={() => router.push(`${basePath}/subjects/new/`)}>
            <Icon name="add" size="sm" />
            New subject
          </Button>
        </div>
      ) : (
        <div
          className={
            layout === "list"
              ? "grid grid-cols-1 gap-lg"
              : "grid grid-cols-1 gap-lg min-[1138px]:grid-cols-3"
          }
        >
          {visible.map((subject) => {
            const facts = live?.facts[subject.id];
            const syllabus = syllabi[subject.id];
            const liveModules = syllabus?.modules ?? [];
            const expanded = openSyllabus === subject.id;
            const modules: ModuleRow[] = liveModules.length
              ? syllabusModules(liveModules, expanded)
              : facts && facts.topics.length > 0
                ? topicModules(facts.topics)
                : [];
            const moduleCount = syllabus
              ? syllabus.total_topics
              : facts
                ? facts.topics.length
                : 0;
            const bar = masteryBar(subject.mastery_pct);
            const due = facts?.due ?? subject.due_count ?? 0;
            const minutes =
              reviewMinutes != null && dueTotal > 0 && live
                ? `${Math.max(1, Math.round((reviewMinutes * due) / dueTotal))} min`
                : due > 0
                  ? `${Math.ceil((due * 30) / 60)} min`
                  : "—";

            return (
              <SubjectCard
                key={subject.id}
                subject={subject}
                bar={bar}
                cardsLabel={facts != null ? `${facts.cards} cards` : liveLoading ? "…" : "0 cards"}
                sourcesLabel={facts != null ? `${facts.sources} sources` : liveLoading ? "…" : "0 sources"}
                due={due}
                minutes={minutes}
                modules={modules}
                moduleCount={moduleCount}
                masteryPct={subject.mastery_pct}
                syllabusLive={Boolean(syllabus)}
                deckOn={deckOn}
                factsLoading={liveLoading && !facts}
                onViewAll={() => setOpenSyllabus((current) => (current === subject.id ? null : subject.id))}
                onExport={() => {
                  downloadDeck(subject.id).catch(() => push("Could not export deck", "error"));
                }}
                menuOpen={menuId === subject.id}
                starting={startingId === subject.id}
                onMenu={() => setMenuId((current) => (current === subject.id ? null : subject.id))}
                onEdit={() => router.push(`${basePath}/subjects/edit/?id=${subject.id}`)}
                onDelete={() => {
                  setMenuId(null);
                  setPending(subject);
                }}
                onStudy={() => void studyNow(subject.id)}
                onOpen={() => router.push(`${basePath}/subjects/detail/?id=${subject.id}`)}
              />
            );
          })}
          <Button
            variant="secondary"
            className="h-auto min-h-11 w-full whitespace-normal border-dashed px-lg py-lg"
            onClick={() => router.push(`${basePath}/subjects/new/`)}
          >
            <span className="flex flex-col items-center gap-sm text-center">
              <Icon name="add" />
              <span>+ New subject</span>
              <span className="max-w-xs text-body-sm font-normal text-text-muted">
                Create a custom curriculum from notes, textbooks, or syllabus files
              </span>
            </span>
          </Button>
        </div>
      )}

      {visible.length === 0 && rows.length > 0 ? (
        <EmptyState title="No matches" message="Try a different filter or search term." />
      ) : null}

      <Card className="flex flex-col items-start justify-between gap-md rounded-lg p-lg shadow-sm md:flex-row md:items-center">
        <div className="flex items-start gap-md">
          <span className="inline-flex h-logo w-logo shrink-0 items-center justify-center rounded-lg border border-border bg-surface text-primary">
            <Icon name="upload_file" />
          </span>
          <div>
            <h2 className="text-headline-sm font-bold text-foreground">Add material to a subject</h2>
            <p className="mt-xs max-w-reading text-body-sm text-text-muted">
              Upload syllabus PDFs, lecture slides, or Markdown notes. Topics and study cards are extracted
              automatically.
            </p>
          </div>
        </div>
        <div className="flex items-center gap-sm">
          <Button variant="secondary" onClick={() => router.push(`${basePath}/subjects/`)}>
            <Icon name="cloud_upload" size="sm" />
            Open a subject to upload
          </Button>
          <Button
            variant="secondary"
            className="hidden min-h-11 min-w-11 px-sm disabled:opacity-100 lg:inline-flex"
            disabled={!importsOn}
            title={importsOn ? "View import history" : "Coming soon"}
            onClick={() => setHistoryOpen(true)}
          >
            <Icon name="history" size="sm" />
            <span className="sr-only">View import history</span>
          </Button>
        </div>
      </Card>

      <Modal open={historyOpen} title="Import history" onClose={() => setHistoryOpen(false)}>
        {imports && imports.length > 0 ? (
          <ul className="flex flex-col gap-sm text-body-sm">
            {imports.map((item) => (
              <li key={item.id}>
                {item.file_name} · {item.subject_name} · {item.status}
              </li>
            ))}
          </ul>
        ) : (
          <p className="text-body-sm text-text-muted">No imports yet.</p>
        )}
      </Modal>

      <Modal open={pending !== null} title="Delete subject" onClose={() => setPending(null)}>
        <p className="mb-md text-body-md">Delete {pending?.name}?</p>
        <Button variant="destructive" onClick={() => void confirmDelete()} data-testid="confirm-delete">
          Delete
        </Button>
      </Modal>
    </section>
  );
}

function SubjectCard({
  subject,
  bar,
  cardsLabel,
  sourcesLabel,
  due,
  minutes,
  modules,
  moduleCount,
  masteryPct,
  syllabusLive,
  deckOn,
  factsLoading,
  menuOpen,
  starting,
  onMenu,
  onEdit,
  onDelete,
  onStudy,
  onViewAll,
  onExport,
  onOpen,
}: {
  subject: Subject;
  bar: SubjectBar;
  cardsLabel: string;
  sourcesLabel: string;
  due: number;
  minutes: string;
  modules: ModuleRow[];
  moduleCount: number;
  masteryPct?: number;
  syllabusLive: boolean;
  deckOn: boolean;
  factsLoading: boolean;
  menuOpen: boolean;
  starting: boolean;
  onMenu: () => void;
  onEdit: () => void;
  onDelete: () => void;
  onStudy: () => void;
  onViewAll: () => void;
  onExport: () => void;
  onOpen: () => void;
}) {
  return (
    <Card className="flex min-w-0 flex-col justify-between rounded-lg p-0 shadow-sm">
      <div className="p-md">
        <div className="mb-sm flex items-start justify-between gap-sm">
          {subject.category ? (
            <Badge label={subject.category} tone="stable" className="rounded-md" />
          ) : (
            <span className="text-label-sm text-text-muted">Uncategorized</span>
          )}
          <div className="relative">
            <Button variant="quiet" className="min-h-11 min-w-11 px-sm" aria-expanded={menuOpen} onClick={onMenu}>
              <Icon name="more_vert" size="sm" />
              <span className="sr-only">Subject options</span>
            </Button>
            {menuOpen ? (
              <div className="absolute right-0 z-dropdown flex min-w-32 flex-col rounded-md border border-border bg-surface p-xs shadow-md">
                <Button variant="quiet" className="min-h-11 justify-start px-sm" onClick={onEdit}>
                  Edit
                </Button>
                <Button variant="quiet-destructive" className="min-h-11 justify-start px-sm" onClick={onDelete}>
                  Delete
                </Button>
              </div>
            ) : null}
          </div>
        </div>
        <div className="flex items-start gap-sm">
          <span className="inline-flex h-11 w-11 shrink-0 items-center justify-center rounded-lg border border-primary-border bg-primary-subtle text-body-md font-bold text-primary">
            {initials(subject.name)}
          </span>
          <div className="min-w-0">
            <Button variant="quiet" className="h-auto min-h-0 justify-start p-0 text-left" onClick={onOpen}>
              <span className="truncate text-headline-sm font-bold text-foreground">{subject.name}</span>
            </Button>
            <p className="mt-xs line-clamp-2 text-body-sm text-text-muted">
              {subject.description || "No description"}
            </p>
          </div>
        </div>
        <div className="mt-md flex flex-col gap-xs">
          {masteryPct != null ? (
            <>
              <div className="flex items-center justify-between text-label-sm">
                <span className="text-text-muted">Mastery Coverage</span>
                <span className={`font-bold ${masteryClass[bar]}`}>{masteryPct}%</span>
              </div>
              <Meter value={masteryPct} tone={bar} />
            </>
          ) : (
            <p className="text-label-sm text-text-muted">Mastery not calculated yet.</p>
          )}
          <div className="flex items-center justify-between text-label-sm text-text-muted">
            {factsLoading ? (
              <>
                <Skeleton className="h-4 w-20" />
                <Skeleton className="h-4 w-20" />
              </>
            ) : (
              <>
                <span>{cardsLabel}</span>
                <span>{sourcesLabel}</span>
              </>
            )}
          </div>
        </div>
      </div>
      <div className="border-y border-border bg-surface-dim px-md py-sm">
        <p className="text-label-sm font-semibold uppercase tracking-wide text-text-muted">Key Syllabus Modules</p>
        <div className="mt-sm flex flex-col gap-xs">
          {modules.length > 0 ? (
            modules.map((module, index) => (
              <div
                key={`${module.title}-${index}`}
                className="flex items-center justify-between gap-sm rounded-md border border-border bg-surface p-sm"
              >
                <span className="flex min-w-0 items-center gap-sm">
                  <span className="text-label-sm text-text-subtle">{String(index + 1).padStart(2, "0")}</span>
                  <span className="truncate text-body-sm font-medium text-foreground">{module.title}</span>
                </span>
                {module.score ? (
                  <Badge label={module.score} tone={toneBadge[module.tone]} className="shrink-0 rounded-full" />
                ) : null}
              </div>
            ))
          ) : (
            <p className="text-body-sm text-text-muted">No topics yet. Upload materials to extract a syllabus.</p>
          )}
        </div>
        {moduleCount > 0 ? (
          <Button
            variant="quiet"
            className="mt-sm w-full disabled:opacity-100"
            disabled={!syllabusLive}
            title={syllabusLive ? undefined : "Enable curriculum to expand the full syllabus"}
            onClick={onViewAll}
          >
            View all {moduleCount} modules
          </Button>
        ) : null}
      </div>
      <div className="flex flex-col gap-sm p-md">
        <div className="flex items-center justify-between text-label-sm">
          <span className="inline-flex items-center gap-xs font-medium text-text-muted">
            <Icon name="schedule" size="sm" />
            {due} due today
          </span>
          <span className="text-text-subtle">{minutes}</span>
        </div>
        <div className="flex items-center gap-sm">
          <Button variant="secondary" className="min-w-0 flex-1 whitespace-nowrap px-sm text-body-sm" onClick={onOpen}>
            Open
          </Button>
          <Button className="min-w-0 flex-1 whitespace-nowrap px-sm text-body-sm" disabled={starting} onClick={onStudy}>
            <Icon name="play_arrow" size="sm" />
            Study now
          </Button>
          <Button
            variant="secondary"
            className="whitespace-nowrap px-sm text-body-sm disabled:opacity-100"
            disabled={!deckOn}
            title={deckOn ? "Download deck.json" : "Coming soon"}
            onClick={onExport}
          >
            <Icon name="file_download" size="sm" />
            Export deck
          </Button>
        </div>
      </div>
    </Card>
  );
}