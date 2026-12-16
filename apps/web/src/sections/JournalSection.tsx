import { useCallback, useEffect, useState } from "react";

import { Badge } from "@self-study/ui/Badge";
import { Button } from "@self-study/ui/Button";
import { Card } from "@self-study/ui/Card";
import { EmptyState } from "@self-study/ui/EmptyState";
import { ErrorState } from "@self-study/ui/ErrorState";
import { Icon } from "@self-study/ui/Icon";
import { Input } from "@self-study/ui/Input";
import { CardListSkeleton } from "@self-study/ui/LoadingSkeletons";
import { PageHeader } from "@self-study/ui/PageHeader";
import { Select } from "@self-study/ui/Select";
import { Tabs } from "@self-study/ui/Tabs";
import { useToast } from "@self-study/ui/useToast";

import {
  createLearnerGoal,
  deleteLearnerGoal,
  listJournal,
  listLearnerGoals,
  listSources,
  listSubjects,
  listTopics,
  updateLearnerGoal,
  type JournalEntry,
  type LearnerGoal,
  type Subject,
  type Topic,
} from "@/lib/api-client";

type Tab = "reflections" | "goals";
type Load<T> = { status: "loading" | "ready" | "error"; items: T[] };

function formatDate(iso: string): string {
  const date = new Date(iso);
  return Number.isNaN(date.getTime()) ? "" : date.toLocaleDateString(undefined, { dateStyle: "medium" });
}

function ReflectionField({ label, value }: { label: string; value: string }) {
  if (!value.trim()) return null;
  return (
    <div className="flex flex-col gap-0.5">
      <p className="text-label-md font-semibold uppercase tracking-wide text-text-muted">{label}</p>
      <p className="whitespace-pre-wrap text-body-md text-foreground">{value}</p>
    </div>
  );
}

function Reflections({ subjectId, subjects }: { subjectId: string; subjects: Subject[] }) {
  const [state, setState] = useState<Load<JournalEntry>>({ status: "loading", items: [] });
  useEffect(() => {
    let live = true;
    setState({ status: "loading", items: [] });
    listJournal({ subject_id: subjectId || undefined })
      .then((items) => live && setState({ status: "ready", items }))
      .catch(() => live && setState({ status: "error", items: [] }));
    return () => {
      live = false;
    };
  }, [subjectId]);

  if (state.status === "loading") return <CardListSkeleton label="Loading reflections" />;
  if (state.status === "error") {
    return <ErrorState title="Journal unavailable" message="Could not load your reflections." />;
  }
  if (state.items.length === 0) {
    return (
      <EmptyState
        title="No reflections yet"
        message="After a tutor lesson you can write how it felt and where to go next. They will appear here."
        data-testid="journal-empty"
      />
    );
  }
  return (
    <ul className="flex flex-col gap-md" data-testid="journal-list">
      {state.items.map((entry) => (
        <li key={entry.id}>
          <Card className="flex flex-col gap-sm" data-testid="journal-entry">
            <div className="flex flex-wrap items-center justify-between gap-sm">
              <h2 className="font-heading text-headline-sm text-foreground">{entry.topic_title || "Lesson"}</h2>
              <span className="flex items-center gap-xs text-body-sm text-text-muted">
                {subjects.find((s) => s.id === entry.subject_id)?.name ?? ""} · {formatDate(entry.created_at)}
              </span>
            </div>
            <ReflectionField label="How it felt" value={entry.felt} />
            <ReflectionField label="What to improve" value={entry.improve} />
            <ReflectionField label="Where next" value={entry.direction} />
          </Card>
        </li>
      ))}
    </ul>
  );
}

function GoalRow({
  goal,
  scopeLabel,
  onChanged,
  onDeleted,
}: {
  goal: LearnerGoal;
  scopeLabel: string;
  onChanged: (goal: LearnerGoal) => void;
  onDeleted: (id: string) => void;
}) {
  const { push } = useToast();
  const [editing, setEditing] = useState(false);
  const [text, setText] = useState(goal.text);

  async function patch(change: { text?: string; active?: boolean }) {
    try {
      onChanged(await updateLearnerGoal(goal.id, change));
      setEditing(false);
    } catch {
      push("Could not update the goal", "error");
    }
  }

  return (
    <li>
      <Card className="flex flex-col gap-sm" data-testid="goal-row">
        <div className="flex flex-wrap items-center gap-xs">
          <Badge label={scopeLabel} tone="neutral" />
          <Badge label={goal.active ? "Active" : "Paused"} tone={goal.active ? "strong" : "neutral"} />
        </div>
        {editing ? (
          <Input label="Goal" value={text} onChange={(event) => setText(event.target.value)} data-testid="goal-edit-input" />
        ) : (
          <p className="text-body-md text-foreground">{goal.text}</p>
        )}
        <div className="flex flex-wrap gap-xs">
          {editing ? (
            <>
              <Button size="sm" disabled={!text.trim()} onClick={() => void patch({ text: text.trim() })}>
                Save
              </Button>
              <Button
                size="sm"
                variant="quiet"
                onClick={() => {
                  setText(goal.text);
                  setEditing(false);
                }}
              >
                Cancel
              </Button>
            </>
          ) : (
            <Button size="sm" variant="secondary" onClick={() => setEditing(true)}>
              <Icon name="edit" size="sm" /> Edit
            </Button>
          )}
          <Button size="sm" variant="secondary" data-testid="goal-toggle" onClick={() => void patch({ active: !goal.active })}>
            {goal.active ? "Pause" : "Activate"}
          </Button>
          <Button
            size="sm"
            variant="quiet-destructive"
            data-testid="goal-delete"
            onClick={async () => {
              try {
                await deleteLearnerGoal(goal.id);
                onDeleted(goal.id);
              } catch {
                push("Could not delete the goal", "error");
              }
            }}
          >
            <Icon name="delete" size="sm" /> Delete
          </Button>
        </div>
      </Card>
    </li>
  );
}

function Goals({ subjects }: { subjects: Subject[] }) {
  const { push } = useToast();
  const [state, setState] = useState<Load<LearnerGoal>>({ status: "loading", items: [] });
  const [scope, setScope] = useState<LearnerGoal["scope"]>("account");
  const [subjectId, setSubjectId] = useState(subjects[0]?.id ?? "");
  const [topicId, setTopicId] = useState("");
  const [topics, setTopics] = useState<Topic[]>([]);
  const [text, setText] = useState("");
  const [saving, setSaving] = useState(false);

  useEffect(() => {
    let live = true;
    listLearnerGoals()
      .then((items) => live && setState({ status: "ready", items }))
      .catch(() => live && setState({ status: "error", items: [] }));
    return () => {
      live = false;
    };
  }, []);

  useEffect(() => {
    if (scope !== "topic" || !subjectId) {
      setTopics([]);
      return;
    }
    let live = true;
    listSources(subjectId)
      .then((sources) => Promise.all(sources.map((source) => listTopics(source.id, false))))
      .then((groups) => {
        if (!live) return;
        const flat = groups.flat();
        setTopics(flat);
        setTopicId((current) => (flat.some((topic) => topic.id === current) ? current : flat[0]?.id ?? ""));
      })
      .catch(() => live && setTopics([]));
    return () => {
      live = false;
    };
  }, [scope, subjectId]);

  const needsSubject = scope !== "account";
  const canAdd = text.trim().length > 0 && (!needsSubject || Boolean(subjectId)) && (scope !== "topic" || Boolean(topicId));

  async function add() {
    setSaving(true);
    try {
      const goal = await createLearnerGoal({
        scope,
        subject_id: needsSubject ? subjectId : undefined,
        topic_id: scope === "topic" ? topicId : undefined,
        text: text.trim(),
      });
      setState((current) => ({ status: "ready", items: [goal, ...current.items] }));
      setText("");
    } catch {
      push("Could not save the goal", "error");
    } finally {
      setSaving(false);
    }
  }

  function scopeLabel(goal: LearnerGoal): string {
    if (goal.scope === "account") return "All subjects";
    const subject = subjects.find((s) => s.id === goal.subject_id)?.name ?? "Subject";
    return goal.scope === "subject" ? subject : `${subject} · topic`;
  }

  return (
    <div className="flex flex-col gap-lg">
      <Card className="flex flex-col gap-md" data-testid="goal-form">
        <div>
          <h2 className="font-heading text-headline-sm text-foreground">Add a learning goal</h2>
          <p className="text-body-md text-text-muted">Active goals steer how the tutor teaches you.</p>
        </div>
        <Select
          label="Applies to"
          value={scope}
          data-testid="goal-scope"
          onChange={(event) => setScope(event.target.value as LearnerGoal["scope"])}
          options={[
            { value: "account", label: "Everything" },
            { value: "subject", label: "One subject" },
            { value: "topic", label: "One topic" },
          ]}
        />
        {needsSubject ? (
          <Select
            label="Subject"
            value={subjectId}
            onChange={(event) => setSubjectId(event.target.value)}
            options={subjects.map((s) => ({ value: s.id, label: s.name }))}
          />
        ) : null}
        {scope === "topic" ? (
          <Select
            label="Topic"
            value={topicId}
            onChange={(event) => setTopicId(event.target.value)}
            options={topics.map((t) => ({ value: t.id, label: t.title }))}
          />
        ) : null}
        <Input
          label="Goal"
          value={text}
          placeholder="e.g. Prefer worked examples before theory"
          data-testid="goal-text"
          onChange={(event) => setText(event.target.value)}
        />
        <Button className="self-end" data-testid="goal-add" disabled={!canAdd || saving} onClick={() => void add()}>
          <Icon name="add" size="sm" /> Add goal
        </Button>
      </Card>
      {state.status === "loading" ? (
        <CardListSkeleton label="Loading goals" />
      ) : state.status === "error" ? (
        <ErrorState title="Goals unavailable" message="Could not load your goals." />
      ) : state.items.length === 0 ? (
        <EmptyState title="No goals yet" message="Add a goal above to personalise your lessons." data-testid="goals-empty" />
      ) : (
        <ul className="flex flex-col gap-md" data-testid="goal-list">
          {state.items.map((goal) => (
            <GoalRow
              key={goal.id}
              goal={goal}
              scopeLabel={scopeLabel(goal)}
              onChanged={(next) =>
                setState((current) => ({ ...current, items: current.items.map((g) => (g.id === next.id ? next : g)) }))
              }
              onDeleted={(id) => setState((current) => ({ ...current, items: current.items.filter((g) => g.id !== id) }))}
            />
          ))}
        </ul>
      )}
    </div>
  );
}

export function JournalSection() {
  const [tab, setTab] = useState<Tab>("reflections");
  const [subjects, setSubjects] = useState<Subject[] | null>(null);
  const [failed, setFailed] = useState(false);
  const [subjectId, setSubjectId] = useState("");

  const load = useCallback(() => {
    setFailed(false);
    listSubjects()
      .then(setSubjects)
      .catch(() => setFailed(true));
  }, []);
  useEffect(load, [load]);

  if (failed) return <ErrorState title="Journal unavailable" message="Could not load subjects." onRetry={load} />;
  if (!subjects) return <CardListSkeleton label="Loading journal" />;

  return (
    <section className="flex w-full min-w-0 max-w-reading flex-col gap-lg" data-testid="journal-page">
      <PageHeader
        title="Journal"
        eyebrow="Learn"
        description="Reflect on lessons and tell the tutor what you are aiming for."
      />
      <Tabs
        items={[
          { id: "reflections", label: "Lesson reflections" },
          { id: "goals", label: "Goals" },
        ]}
        value={tab}
        onChange={(id) => setTab(id as Tab)}
        data-testid="journal-tabs"
      />
      {tab === "reflections" ? (
        <>
          <Select
            label="Subject"
            value={subjectId}
            onChange={(event) => setSubjectId(event.target.value)}
            options={[{ value: "", label: "All subjects" }, ...subjects.map((s) => ({ value: s.id, label: s.name }))]}
          />
          <Reflections subjectId={subjectId} subjects={subjects} />
        </>
      ) : (
        <Goals subjects={subjects} />
      )}
    </section>
  );
}
