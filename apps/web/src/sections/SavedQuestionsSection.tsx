import { useEffect, useState } from "react";

import { Badge } from "@self-study/ui/Badge";
import { Button } from "@self-study/ui/Button";
import { Card } from "@self-study/ui/Card";
import { ContentChunk } from "@self-study/ui/ContentChunk";
import { EmptyState } from "@self-study/ui/EmptyState";
import { ErrorState } from "@self-study/ui/ErrorState";
import { Icon } from "@self-study/ui/Icon";
import { CardListSkeleton } from "@self-study/ui/LoadingSkeletons";
import { PageHeader } from "@self-study/ui/PageHeader";
import { Select } from "@self-study/ui/Select";
import { Textarea } from "@self-study/ui/Textarea";
import { useToast } from "@self-study/ui/useToast";

import {
  chatAboutSavedQuestion,
  deleteSavedQuestion,
  listSavedQuestions,
  listSubjects,
  updateSavedQuestion,
  type SavedQuestion,
  type Subject,
} from "@/lib/api-client";

type ChatTurn = { role: "user" | "assistant"; content: string };

function optionList(options: SavedQuestion["options"]): string[] {
  if (!options) return [];
  if (Array.isArray(options)) return options.filter((item): item is string => typeof item === "string");
  return Object.values(options).filter((item): item is string => typeof item === "string");
}

function ChatPanel({ saved }: { saved: SavedQuestion }) {
  const [turns, setTurns] = useState<ChatTurn[]>([]);
  const [text, setText] = useState("");
  const [busy, setBusy] = useState(false);
  const [failed, setFailed] = useState(false);

  async function send() {
    const body = text.trim();
    if (!body || busy) return;
    setBusy(true);
    setFailed(false);
    try {
      const reply = await chatAboutSavedQuestion(saved.id, body, turns);
      setTurns((current) => [...current, { role: "user", content: body }, { role: "assistant", content: reply }]);
      setText("");
    } catch {
      setFailed(true);
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="flex flex-col gap-sm rounded-md border border-border bg-surface-dim p-md" data-testid="saved-chat">
      {turns.length === 0 ? (
        <p className="text-body-sm text-text-muted">Ask anything about this question — why an option is wrong, a simpler example…</p>
      ) : (
        <ul className="flex max-h-72 flex-col gap-sm overflow-y-auto">
          {turns.map((turn, index) => (
            <li
              key={index}
              className={
                turn.role === "user"
                  ? "self-end rounded-md bg-primary-subtle px-sm py-xs text-body-md text-foreground"
                  : "self-start rounded-md border border-border bg-surface px-sm py-xs"
              }
            >
              {turn.role === "assistant" ? <ContentChunk markdown={turn.content} size="md" /> : turn.content}
            </li>
          ))}
        </ul>
      )}
      {busy ? (
        <p role="status" className="text-body-sm text-text-muted">
          Thinking…
        </p>
      ) : null}
      {failed ? (
        <p role="alert" className="text-body-sm text-status-weak">
          The tutor could not answer. Check that an AI provider is configured, then try again.
        </p>
      ) : null}
      <Textarea
        label="Your question"
        value={text}
        data-testid="saved-chat-input"
        disabled={busy}
        onChange={(event) => setText(event.target.value)}
        onKeyDown={(event) => {
          if (event.key === "Enter" && !event.shiftKey && !event.nativeEvent.isComposing) {
            event.preventDefault();
            void send();
          }
        }}
      />
      <Button className="self-end" data-testid="saved-chat-send" disabled={busy || !text.trim()} onClick={() => void send()}>
        <Icon name="send" size="sm" /> Send
      </Button>
    </div>
  );
}

function SavedCard({
  saved,
  onChanged,
  onDeleted,
}: {
  saved: SavedQuestion;
  onChanged: (item: SavedQuestion) => void;
  onDeleted: (id: string) => void;
}) {
  const { push } = useToast();
  const [note, setNote] = useState(saved.note ?? "");
  const [chat, setChat] = useState(false);
  const [saving, setSaving] = useState(false);
  const options = optionList(saved.options);
  const dirty = note !== (saved.note ?? "");

  return (
    <li>
      <Card className="flex flex-col gap-md" data-testid="saved-question">
        <div className="flex flex-wrap items-start justify-between gap-sm">
          <p className="min-w-0 flex-1 text-body-lg font-medium text-foreground">{saved.stem}</p>
          {saved.correct !== null && saved.correct !== undefined ? (
            <Badge label={saved.correct ? "You got it right" : "You got it wrong"} tone={saved.correct ? "strong" : "weak"} />
          ) : null}
        </div>
        {options.length > 0 ? (
          <ul className="flex flex-col gap-xs">
            {options.map((option) => (
              <li
                key={option}
                className={
                  option === saved.correct_option
                    ? "rounded-md border border-status-strong-border bg-status-strong-bg px-sm py-xs text-body-md text-foreground"
                    : option === saved.user_answer
                      ? "rounded-md border border-status-weak-border bg-status-weak-bg px-sm py-xs text-body-md text-foreground"
                      : "rounded-md border border-border-subtle px-sm py-xs text-body-md text-text-muted"
                }
              >
                {option}
              </li>
            ))}
          </ul>
        ) : saved.user_answer ? (
          <p className="text-body-md text-text-muted">
            <span className="font-semibold text-foreground">Your answer: </span>
            {saved.user_answer}
          </p>
        ) : null}
        {saved.model_answer || saved.explanation ? (
          <div className="rounded-md border border-primary-border bg-primary-subtle p-md">
            {saved.model_answer ? <ContentChunk markdown={saved.model_answer} size="md" /> : null}
            {saved.explanation ? <ContentChunk markdown={saved.explanation} size="md" /> : null}
          </div>
        ) : null}
        <Textarea
          label="My note"
          value={note}
          data-testid="saved-note"
          onChange={(event) => setNote(event.target.value)}
        />
        <div className="flex flex-wrap gap-xs">
          <Button
            size="sm"
            data-testid="saved-note-save"
            disabled={!dirty || saving}
            onClick={async () => {
              setSaving(true);
              try {
                onChanged(await updateSavedQuestion(saved.id, { note }));
              } catch {
                push("Could not save the note", "error");
              } finally {
                setSaving(false);
              }
            }}
          >
            Save note
          </Button>
          <Button size="sm" variant="secondary" data-testid="saved-chat-toggle" onClick={() => setChat((open) => !open)}>
            <Icon name="chat" size="sm" /> Chat about this
          </Button>
          <Button
            size="sm"
            variant="quiet-destructive"
            data-testid="saved-delete"
            onClick={async () => {
              try {
                await deleteSavedQuestion(saved.id);
                onDeleted(saved.id);
              } catch {
                push("Could not remove the question", "error");
              }
            }}
          >
            <Icon name="delete" size="sm" /> Remove
          </Button>
        </div>
        {chat ? <ChatPanel saved={saved} /> : null}
      </Card>
    </li>
  );
}

export function SavedQuestionsSection() {
  const [subjects, setSubjects] = useState<Subject[]>([]);
  const [subjectId, setSubjectId] = useState("");
  const [items, setItems] = useState<SavedQuestion[]>([]);
  const [status, setStatus] = useState<"loading" | "ready" | "error">("loading");
  const [attempt, setAttempt] = useState(0);

  useEffect(() => {
    listSubjects()
      .then(setSubjects)
      .catch(() => setSubjects([]));
  }, []);

  useEffect(() => {
    let live = true;
    setStatus("loading");
    listSavedQuestions(subjectId || undefined)
      .then((rows) => {
        if (!live) return;
        setItems(rows);
        setStatus("ready");
      })
      .catch(() => live && setStatus("error"));
    return () => {
      live = false;
    };
  }, [subjectId, attempt]);

  return (
    <section className="flex w-full min-w-0 max-w-reading flex-col gap-lg" data-testid="saved-page">
      <PageHeader
        title="Saved questions"
        eyebrow="Practice"
        description="Questions you bookmarked from quizzes. Add notes or ask the tutor about them."
      />
      <Select
        label="Subject"
        value={subjectId}
        onChange={(event) => setSubjectId(event.target.value)}
        options={[{ value: "", label: "All subjects" }, ...subjects.map((s) => ({ value: s.id, label: s.name }))]}
      />
      {status === "loading" ? (
        <CardListSkeleton label="Loading saved questions" />
      ) : status === "error" ? (
        <ErrorState
          title="Saved questions unavailable"
          message="Could not load your saved questions."
          onRetry={() => setAttempt((n) => n + 1)}
        />
      ) : items.length === 0 ? (
        <EmptyState
          title="Nothing saved yet"
          message="Use “Save for later” on a quiz answer to keep a question here."
          data-testid="saved-empty"
        />
      ) : (
        <ul className="flex flex-col gap-md" data-testid="saved-list">
          {items.map((item) => (
            <SavedCard
              key={item.id}
              saved={item}
              onChanged={(next) => setItems((rows) => rows.map((row) => (row.id === next.id ? next : row)))}
              onDeleted={(id) => setItems((rows) => rows.filter((row) => row.id !== id))}
            />
          ))}
        </ul>
      )}
    </section>
  );
}
