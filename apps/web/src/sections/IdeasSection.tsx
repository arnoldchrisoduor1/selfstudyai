import { useEffect, useMemo, useState } from "react";

import { Badge } from "@self-study/ui/Badge";
import { Button } from "@self-study/ui/Button";
import { Card } from "@self-study/ui/Card";
import { EmptyState } from "@self-study/ui/EmptyState";
import { PageHeader } from "@self-study/ui/PageHeader";
import { Select } from "@self-study/ui/Select";
import { Textarea } from "@self-study/ui/Textarea";
import { Input } from "@self-study/ui/Input";

import { MaterialPicker } from "@/components/MaterialPicker";
import { QuizTopicScopePicker } from "@/components/QuizTopicScopePicker";
import { listSources, listSubjects, listTopics, type Source, type Subject, type Topic } from "@/lib/api-client";

type Level = "degree" | "masters" | "phd";
type Kind = "blog" | "project";

interface Idea {
  id: string;
  kind: Kind;
  level: Level;
  title: string;
  blurb: string;
}

interface Draft {
  id: string;
  title: string;
  body: string;
  level: Level;
  updated: string;
}

const LEVELS: { id: Level; label: string }[] = [
  { id: "degree", label: "Degree" },
  { id: "masters", label: "Masters" },
  { id: "phd", label: "PhD" },
];

const DRAFT_KEY = "ssai-blog-drafts";

function ideasFor(topic: string, book: string): Idea[] {
  const rows: Array<Omit<Idea, "id">> = [
    {
      kind: "blog",
      level: "degree",
      title: `What ${topic} is, in plain language`,
      blurb: `Explain ${topic} the way a first-year course would. Use one concrete scene from ${book}.`,
    },
    {
      kind: "blog",
      level: "masters",
      title: `Two ways to use ${topic}`,
      blurb: `Compare two real applications of ${topic}. Say what ${book} claims, and where a working system would choose differently.`,
    },
    {
      kind: "blog",
      level: "phd",
      title: `Where ${topic} stops working`,
      blurb: `State a limit of ${topic} in practice. Say how you would measure that limit, starting from the claims in ${book}.`,
    },
    {
      kind: "project",
      level: "degree",
      title: `A small demo of ${topic}`,
      blurb: `Build a tiny tool that shows ${topic} on one example taken from ${book}.`,
    },
    {
      kind: "project",
      level: "masters",
      title: `A design tradeoff around ${topic}`,
      blurb: `Design something that must pick between two constraints of ${topic}. Ground the choice in ${book}.`,
    },
    {
      kind: "project",
      level: "phd",
      title: `A test of the limit of ${topic}`,
      blurb: `Specify an experiment or instrument that would show when ${topic}, as described in ${book}, fails in a real setting.`,
    },
  ];
  return rows.map((row) => ({ ...row, id: `${row.kind}:${row.level}:${topic}` }));
}

function readDrafts(): Draft[] {
  if (typeof window === "undefined") return [];
  try {
    const raw = window.localStorage.getItem(DRAFT_KEY);
    const parsed = raw ? (JSON.parse(raw) as Draft[]) : [];
    return Array.isArray(parsed) ? parsed : [];
  } catch {
    return [];
  }
}

export function IdeasSection() {
  const [subjects, setSubjects] = useState<Subject[]>([]);
  const [subjectId, setSubjectId] = useState("");
  const [sources, setSources] = useState<Source[]>([]);
  const [sourceIds, setSourceIds] = useState<string[]>([]);
  const [topics, setTopics] = useState<Topic[]>([]);
  const [topicIds, setTopicIds] = useState<string[]>([]);
  const [drafts, setDrafts] = useState<Draft[]>([]);
  const [title, setTitle] = useState("");
  const [body, setBody] = useState("");
  const [level, setLevel] = useState<Level>("degree");
  const [status, setStatus] = useState<"loading" | "ready" | "error">("loading");

  useEffect(() => {
    setDrafts(readDrafts());
    listSubjects()
      .then((rows) => {
        setSubjects(rows);
        if (rows[0]) setSubjectId(rows[0].id);
        setStatus("ready");
      })
      .catch(() => setStatus("error"));
  }, []);

  useEffect(() => {
    if (!subjectId) return;
    let live = true;
    listSources(subjectId)
      .then((rows) => {
        if (!live) return;
        setSources(rows);
        setSourceIds(rows[0] ? [rows[0].id] : []);
      })
      .catch(() => {
        if (live) setSources([]);
      });
    return () => {
      live = false;
    };
  }, [subjectId]);

  useEffect(() => {
    if (sourceIds.length === 0) {
      setTopics([]);
      setTopicIds([]);
      return;
    }
    let live = true;
    Promise.all(sourceIds.map((id) => listTopics(id, true)))
      .then((groups) => {
        if (!live) return;
        const flat = groups.flat();
        setTopics(flat);
        setTopicIds((current) => current.filter((id) => flat.some((topic) => topic.id === id)).slice(0, 3));
      })
      .catch(() => {
        if (live) setTopics([]);
      });
    return () => {
      live = false;
    };
  }, [sourceIds]);

  const bookLabel = useMemo(() => {
    const titles = sources.filter((source) => sourceIds.includes(source.id)).map((source) => source.title);
    return titles.length ? titles.join(" and ") : "your notes";
  }, [sources, sourceIds]);

  const ideas = useMemo(() => {
    const chosen = topics.filter((topic) => topicIds.includes(topic.id)).slice(0, 3);
    return chosen.flatMap((topic) => ideasFor(topic.title, bookLabel));
  }, [topics, topicIds, bookLabel]);

  function saveDraft() {
    const nextTitle = title.trim();
    const nextBody = body.trim();
    if (!nextTitle || !nextBody) return;
    const draft: Draft = {
      id: `${Date.now()}`,
      title: nextTitle,
      body: nextBody,
      level,
      updated: new Date().toISOString(),
    };
    const next = [draft, ...drafts].slice(0, 20);
    setDrafts(next);
    window.localStorage.setItem(DRAFT_KEY, JSON.stringify(next));
    setTitle("");
    setBody("");
  }

  if (status === "error") {
    return <EmptyState title="Ideas unavailable" message="The subject list did not load." />;
  }
  if (!subjects.length && status === "ready") {
    return <EmptyState title="No subjects" message="Add a subject and a book before asking for ideas." />;
  }

  return (
    <section className="flex w-full min-w-0 flex-col gap-lg" data-testid="ideas">
      <PageHeader
        title="Ideas"
        eyebrow="Learn"
        description="Blog and project prompts from the books and topics you are studying. Drafts stay in this browser."
      />
      <Card className="flex flex-col gap-md p-md">
        <Select
          label="Subject"
          value={subjectId}
          onChange={(event) => setSubjectId(event.target.value)}
          options={subjects.map((subject) => ({ value: subject.id, label: subject.name }))}
        />
        <MaterialPicker
          sources={sources.map((source) => ({ id: source.id, title: source.title }))}
          selectedIds={sourceIds}
          onChange={setSourceIds}
        />
        {topics.length === 0 ? (
          <p className="text-body-sm text-text-muted">Select a material to see its topics.</p>
        ) : (
          <QuizTopicScopePicker topics={topics} selectedIds={topicIds} onSelectedIdsChange={(ids) => setTopicIds(ids.slice(0, 3))} />
        )}
      </Card>

      {(["blog", "project"] as const).map((kind) => (
        <div key={kind} className="flex flex-col gap-sm">
          <h2 className="font-heading text-headline-sm text-foreground">{kind === "blog" ? "Blog ideas" : "Project ideas"}</h2>
          <div className="grid grid-cols-1 gap-md lg:grid-cols-3">
            {LEVELS.map((row) => {
              const matches = ideas.filter((idea) => idea.kind === kind && idea.level === row.id);
              return (
                <Card key={row.id} className="flex min-w-0 flex-col gap-sm p-md">
                  <Badge label={row.label} tone={row.id === "phd" ? "review" : row.id === "masters" ? "stable" : "strong"} />
                  {matches.length === 0 ? (
                    <p className="text-body-sm text-text-muted">Check up to three topics.</p>
                  ) : (
                    matches.map((idea) => (
                      <div key={idea.id} className="flex flex-col gap-xs">
                        <p className="text-body-md font-semibold text-foreground">{idea.title}</p>
                        <p className="text-body-sm text-text-muted">{idea.blurb}</p>
                        <Button
                          type="button"
                          variant="secondary"
                          size="sm"
                          className="self-start"
                          onClick={() => {
                            setTitle(idea.title);
                            setLevel(idea.level);
                            setBody(idea.blurb);
                          }}
                        >
                          Use as draft
                        </Button>
                      </div>
                    ))
                  )}
                </Card>
              );
            })}
          </div>
        </div>
      ))}

      <Card className="flex flex-col gap-md p-md">
        <h2 className="font-heading text-headline-sm text-foreground">Write a blog draft</h2>
        <Select
          label="Level"
          value={level}
          onChange={(event) => setLevel(event.target.value as Level)}
          options={LEVELS.map((row) => ({ value: row.id, label: row.label }))}
        />
        <Input label="Title" value={title} onChange={(event) => setTitle(event.target.value)} />
        <Textarea label="Draft" value={body} onChange={(event) => setBody(event.target.value)} rows={8} />
        <Button type="button" className="self-start" disabled={!title.trim() || !body.trim()} onClick={saveDraft}>
          Save draft
        </Button>
        {drafts.length === 0 ? (
          <p className="text-body-sm text-text-muted">No drafts saved in this browser yet.</p>
        ) : (
          <ul className="flex list-none flex-col gap-sm">
            {drafts.map((draft) => (
              <li key={draft.id} className="rounded-md border border-border p-sm">
                <p className="text-body-md font-semibold text-foreground">{draft.title}</p>
                <p className="text-label-sm text-text-muted">{draft.level}</p>
                <p className="mt-xs whitespace-pre-wrap text-body-sm text-text-muted">{draft.body}</p>
              </li>
            ))}
          </ul>
        )}
      </Card>
    </section>
  );
}
