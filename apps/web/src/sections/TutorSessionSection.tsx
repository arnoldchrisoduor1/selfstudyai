import { useCallback, useEffect, useRef, useState } from "react";
import { useRouter } from "next/router";

import { ActionBar } from "@self-study/ui/ActionBar";
import { AnswerEditor } from "@self-study/ui/AnswerEditor";
import { Button } from "@self-study/ui/Button";
import { Card } from "@self-study/ui/Card";
import { ContentChunk } from "@self-study/ui/ContentChunk";
import { EmptyState } from "@self-study/ui/EmptyState";
import { ErrorState } from "@self-study/ui/ErrorState";
import { FeedbackPanel } from "@self-study/ui/FeedbackPanel";
import { Icon } from "@self-study/ui/Icon";
import { LessonSkeleton } from "@self-study/ui/LoadingSkeletons";
import { MessageList, type MessageListItem } from "@self-study/ui/MessageList";
import { Modal } from "@self-study/ui/Modal";
import { OptionList } from "@self-study/ui/OptionList";
import { PageHeader } from "@self-study/ui/PageHeader";
import { ProgressRail } from "@self-study/ui/ProgressRail";
import { ProvenanceBadge, type Provenance } from "@self-study/ui/ProvenanceBadge";
import { QuestionCard } from "@self-study/ui/QuestionCard";
import { ResultCard } from "@self-study/ui/ResultCard";
import { SourceSnippet } from "@self-study/ui/SourceSnippet";
import { Textarea } from "@self-study/ui/Textarea";
import {
  ApiError,
  fetchSourcePageObjectUrl,
  getTutorSession,
  listSources,
  listSubjects,
  listTopics,
  listTutorSessions,
  restartTutorSession,
  startTutorSession,
  tutorAct,
  tutorAnswer,
  tutorChat,
  type QuestionPublic,
  type Subject,
  type Topic,
  type TutorMessage,
  type TutorSessionSummary,
  type TutorSessionView,
} from "@/lib/api-client";
import { ChallengePagePreview } from "@/components/ChallengePagePreview";
import {
  isExerciseTopic,
  isTutorLessonTopic,
  TutorTopicPicker,
} from "@/components/TutorTopicPicker";
import { useChunkSourceSnippet } from "@/hooks/useChunkSourceSnippet";
import { basePath } from "@/lib/nav";

function actionId(prefix: string): string {
  return `${prefix}-${Date.now()}-${Math.random().toString(16).slice(2)}`;
}

function asProvenance(value: string | null | undefined): Provenance {
  if (value === "supplemented") return "supplemented";
  return "from_source";
}

function optionLabels(options: QuestionPublic["options"]): string[] {
  if (!Array.isArray(options)) return [];
  return options.filter((item): item is string => typeof item === "string");
}

function formatRelativeActivity(iso: string): string {
  const then = new Date(iso).getTime();
  if (Number.isNaN(then)) return "";
  const diffMs = Date.now() - then;
  const minutes = Math.floor(diffMs / 60_000);
  if (minutes < 1) return "just now";
  if (minutes < 60) return `${minutes}m ago`;
  const hours = Math.floor(minutes / 60);
  if (hours < 24) return `${hours}h ago`;
  const days = Math.floor(hours / 24);
  return `${days}d ago`;
}

function toMessages(rows: TutorMessage[], pending: MessageListItem | null): MessageListItem[] {
  const saved: MessageListItem[] = rows.map((row) => ({
    id: row.id,
    role: row.role,
    content: row.content,
    status: row.streaming_finished ? "complete" : "streaming",
  }));
  return pending ? [...saved, pending] : saved;
}

function resumeTopicTitle(row: TutorSessionSummary, topicById: Map<string, Topic>): string {
  const fromApi = row.topic_title?.trim();
  if (fromApi && fromApi !== "Topic") return fromApi;
  const fromList = topicById.get(row.topic_id)?.title?.trim();
  if (fromList) return fromList;
  return "Untitled topic";
}

function resumeStepLabel(row: TutorSessionSummary): string {
  const step = row.outline_step ?? row.step + 1;
  const total = row.outline_total;
  if (total != null && total > 0) return `Step ${step} of ${total}`;
  return `Step ${Math.max(step, 1)}`;
}

export function TutorSessionSection({ sessionId }: { sessionId: string }) {
  const router = useRouter();
  const [notice, setNotice] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [subjects, setSubjects] = useState<Subject[] | null>(null);
  const [topics, setTopics] = useState<Topic[]>([]);
  const [topicById, setTopicById] = useState<Map<string, Topic>>(() => new Map());
  const [sessions, setSessions] = useState<TutorSessionSummary[]>([]);
  const [subjectId, setSubjectId] = useState("");
  const [topicId, setTopicId] = useState("");
  const [session, setSession] = useState<TutorSessionView | null>(null);
  const [status, setStatus] = useState<"loading" | "ready" | "error">("loading");
  const [error, setError] = useState("The tutor did not respond.");
  const [selected, setSelected] = useState<string | null>(null);
  const [written, setWritten] = useState("");
  const [chatText, setChatText] = useState("");
  const [chatBusy, setChatBusy] = useState(false);
  const [pendingMessage, setPendingMessage] = useState<MessageListItem | null>(null);
  const [confirm, setConfirm] = useState<"skip_check" | "skip_topic" | null>(null);
  const [failedChat, setFailedChat] = useState<string | null>(null);
  const [previewChallenge, setPreviewChallenge] = useState<Topic | null>(null);
  const chunkBodyRef = useRef<HTMLDivElement>(null);
  const sourceSnippetChunkId =
    session?.current_chunk?.citations?.chunk_ids?.[0] ?? session?.current_chunk?.id ?? null;
  const sourceSnippet = useChunkSourceSnippet(sourceSnippetChunkId);

  const loadPicker = useCallback(async () => {
    const [subjectRows, sessionRows] = await Promise.all([listSubjects(), listTutorSessions()]);
    setSubjects(subjectRows);
    setSessions(sessionRows.filter((row) => !row.ended_at));
    const first = subjectRows[0]?.id ?? "";
    setSubjectId((current) => current || first);
  }, []);

  const loadSession = useCallback(async (id: string) => {
    const view = await getTutorSession(id);
    setSession(view);
    setSelected(null);
    setWritten("");
  }, []);

  useEffect(() => {
    let live = true;
    setStatus("loading");
    const task = sessionId
      ? loadSession(sessionId).then(() => loadPicker())
      : loadPicker();
    task
      .then(() => {
        if (live) setStatus("ready");
      })
      .catch((err: unknown) => {
        if (!live) return;
        setError(err instanceof ApiError && err.status === 404 ? "Tutor mode is off." : "The tutor did not respond.");
        setStatus("error");
      });
    return () => {
      live = false;
    };
  }, [sessionId, loadPicker, loadSession]);

  useEffect(() => {
    if (!router.isReady || sessionId || subjects === null) return;
    const fromSubject = typeof router.query.subject_id === "string" ? router.query.subject_id : "";
    const fromTopic = typeof router.query.topic_id === "string" ? router.query.topic_id : "";
    if (fromSubject && subjects.some((row) => row.id === fromSubject)) {
      setSubjectId(fromSubject);
    }
    if (fromTopic) {
      setTopicId(fromTopic);
    }
  }, [router.isReady, router.query.subject_id, router.query.topic_id, sessionId, subjects]);

  useEffect(() => {
    if (!subjectId) {
      setTopics([]);
      setTopicById(new Map());
      return;
    }
    let live = true;
    listSources(subjectId)
      .then(async (sources) => {
        // Full tree for resume titles (old API may omit topic_title); study-only for picker.
        const groups = await Promise.all(sources.map((source) => listTopics(source.id, false)));
        if (!live) return;
        const flat = groups.flat();
        const byId = new Map(flat.map((topic) => [topic.id, topic]));
        setTopicById(byId);
        const lessons = flat.filter(isTutorLessonTopic);
        setTopics(flat);
        setTopicId((current) =>
          lessons.some((topic) => topic.id === current) ? current : lessons[0]?.id ?? "",
        );
      })
      .catch(() => {
        if (live) {
          setTopics([]);
          setTopicById(new Map());
        }
      });
    return () => {
      live = false;
    };
  }, [subjectId]);

  async function openSession(id: string) {
    await router.push(`${basePath}/tutor/?id=${encodeURIComponent(id)}`);
  }

  async function applyView(next: TutorSessionView) {
    setSession(next);
    setSelected(null);
    setWritten("");
    if (next.session_id !== sessionId) await openSession(next.session_id);
  }

  async function run(task: () => Promise<TutorSessionView>) {
    if (busy) return;
    setBusy(true);
    setNotice(null);
    try {
      await applyView(await task());
    } catch (err) {
      if (err instanceof ApiError && err.status === 402) {
        setSession((current) => (current ? { ...current, credit_blocked: true } : current));
        setNotice("Session credit cap reached. Already-served checks can still be answered.");
        return;
      }
      if (err instanceof ApiError && err.status === 409) {
        setNotice("That step changed. Reloading the session.");
        if (sessionId) await loadSession(sessionId).catch(() => undefined);
        return;
      }
      setNotice("The tutor action failed.");
    } finally {
      setBusy(false);
    }
  }

  async function sendChat(text: string) {
    if (!session || session.credit_blocked || session.ended_at) return;
    const body = text.trim();
    if (!body) return;
    setChatBusy(true);
    setFailedChat(null);
    setPendingMessage({ id: "pending-stream", role: "assistant", content: "", status: "streaming" });
    try {
      const streamed = await tutorChat(session.session_id, body);
      setPendingMessage({ id: "pending-stream", role: "assistant", content: streamed, status: "streaming" });
      const fresh = await getTutorSession(session.session_id);
      setSession(fresh);
      setPendingMessage(null);
      setChatText("");
    } catch (err) {
      setPendingMessage({
        id: "pending-failed",
        role: "assistant",
        content: body,
        status: "failed",
      });
      setFailedChat(body);
      if (err instanceof ApiError && err.status === 402) {
        setSession((current) => (current ? { ...current, credit_blocked: true } : current));
      }
    } finally {
      setChatBusy(false);
    }
  }

  if (status === "loading") {
    return (
      <div data-testid="tutor-loading">
        <LessonSkeleton label="Loading your tutor session" />
      </div>
    );
  }
  if (status === "error") {
    return <ErrorState title="Tutor unavailable" message={error} onRetry={() => router.reload()} />;
  }
  const openSessions = sessions.filter((row) => row.subject_id === subjectId || !subjectId);
  const lessonTopics = topics.filter(isTutorLessonTopic);
  const challengeTopics = topics.filter(isExerciseTopic);

  if (!sessionId || !session) {
    if (!subjects || subjects.length === 0) {
      return (
        <EmptyState
          title="No subjects yet"
          message="Add a subject and a source, then start a tutor topic."
          data-testid="tutor-empty"
        />
      );
    }
    return (
      <section className="flex w-full min-w-0 flex-col gap-lg" data-testid="tutor-picker">
        <PageHeader
          title="Tutor"
          eyebrow="Learn"
          description="Pick a topic and the tutor walks you through it step by step, with a short check after each part."
        />
        <Card className="flex flex-col gap-md">
          <p className="text-label-md font-semibold uppercase tracking-wide text-text-muted">1 · Choose a subject</p>
          <ActionBar label="Subjects">
            {subjects.map((subject) => (
              <Button
                key={subject.id}
                variant={subject.id === subjectId ? "primary" : "secondary"}
                data-testid="tutor-subject"
                onClick={() => setSubjectId(subject.id)}
              >
                {subject.name}
              </Button>
            ))}
          </ActionBar>
          {lessonTopics.length === 0 ? (
            <EmptyState
              title="No study topics"
              message="Front matter and indexes are hidden. Upload material with chapter headings to teach."
            />
          ) : (
            <>
              <p className="text-label-md font-semibold uppercase tracking-wide text-text-muted">2 · Choose a topic</p>
              <TutorTopicPicker topics={topics} value={topicId} onChange={setTopicId} />
            </>
          )}
          <ActionBar>
            <Button
              disabled={!topicId || busy}
              data-testid="tutor-start"
              onClick={() =>
                run(() => startTutorSession({ subject_id: subjectId, topic_id: topicId }))
              }
            >
              <Icon name="play_arrow" size="sm" />
              {busy ? "Preparing lesson…" : "Start lesson"}
            </Button>
            <Button
              variant="secondary"
              disabled={!subjectId || lessonTopics.length === 0 || busy}
              data-testid="tutor-weak"
              title="Let the tutor pick the topic you struggle with most"
              onClick={() => run(() => startTutorSession({ subject_id: subjectId }))}
            >
              <Icon name="target" size="sm" />
              Work on my weakest topic
            </Button>
          </ActionBar>
        </Card>
        {challengeTopics.length > 0 ? (
          <Card className="flex flex-col gap-md" data-testid="tutor-challenges">
            <div className="flex flex-col gap-xs">
              <h2 className="font-heading text-headline-sm text-foreground">Practice exercises found</h2>
              <p className="text-body-md text-text-muted">
                These sections contain exercises. Practise them as a quiz — questions are generated from those
                pages rather than taught as a lesson.
              </p>
            </div>
            <ul className="flex max-h-56 flex-col gap-xs overflow-y-auto">
              {challengeTopics.map((topic) => (
                <li
                  key={topic.id}
                  className="flex min-h-11 flex-wrap items-center justify-between gap-sm rounded-md border border-border-subtle px-sm py-xs"
                >
                  <span className="min-w-0 flex-1 truncate text-body-md text-foreground">
                    {topic.title}
                  </span>
                  <div className="flex shrink-0 flex-wrap gap-xs">
                    <Button
                      type="button"
                      variant="secondary"
                      size="sm"
                      data-testid="tutor-challenge-preview"
                      onClick={() => setPreviewChallenge(topic)}
                    >
                      Preview page
                    </Button>
                    <Button
                      type="button"
                      variant="secondary"
                      size="sm"
                      data-testid="tutor-challenge-quiz"
                      onClick={() =>
                        router.push(
                          `${basePath}/quizzes/?subject_id=${encodeURIComponent(subjectId)}&topic_id=${encodeURIComponent(topic.id)}`,
                        )
                      }
                    >
                      Practice
                    </Button>
                  </div>
                </li>
              ))}
            </ul>
            <Button
              type="button"
              variant="primary"
              data-testid="tutor-challenges-all"
              onClick={() => {
                const ids = challengeTopics.map((topic) => topic.id).join(",");
                router.push(
                  `${basePath}/quizzes/?subject_id=${encodeURIComponent(subjectId)}&topic_ids=${encodeURIComponent(ids)}`,
                );
              }}
            >
              Practice all challenges
            </Button>
            <ChallengePagePreview
              topic={previewChallenge}
              open={Boolean(previewChallenge)}
              onClose={() => setPreviewChallenge(null)}
            />
          </Card>
        ) : null}
        <Card className="flex flex-col gap-sm">
          <h2 className="font-heading text-headline-sm text-foreground">Continue where you left off</h2>
          {openSessions.length === 0 ? (
            <p className="text-body-sm text-text-muted">No open tutor sessions for this subject.</p>
          ) : (
            <ul className="flex flex-col gap-sm">
              {openSessions.map((row) => {
                const title = resumeTopicTitle(row, topicById);
                return (
                  <li key={row.id}>
                    <Button
                      variant="secondary"
                      className="h-auto w-full justify-start whitespace-normal py-sm text-left"
                      data-testid="tutor-resume"
                      onClick={() => openSession(row.id)}
                    >
                      <span className="flex min-w-0 flex-col gap-xs">
                        <span className="font-medium text-foreground">{title}</span>
                        <span className="text-body-sm text-text-muted">
                          {resumeStepLabel(row)} · {formatRelativeActivity(row.last_activity_at)}
                        </span>
                      </span>
                    </Button>
                  </li>
                );
              })}
            </ul>
          )}
        </Card>
      </section>
    );
  }

  const blocked = session.credit_blocked;
  const ended = Boolean(session.ended_at);
  const depthCapped = session.depth_reached >= session.max_depth;
  const question = session.pending_check?.question ?? null;
  const application = session.phase === "gate_passed" ? session.application_question : null;
  const activeQuestion = question ?? application;
  const options = activeQuestion ? optionLabels(activeQuestion.options) : [];
  const messages = toMessages(session.messages, pendingMessage);
  const railIndex = session.outline.findIndex((step) => step.id === session.current_chunk?.id);
  const currentIndex = railIndex >= 0 ? railIndex : 0;

  return (
    <section
      className="flex w-full min-w-0 flex-col gap-lg"
      data-testid="tutor-session"
      data-step={session.step}
      data-phase={session.phase}
    >
      <PageHeader
        title={session.topic_title || "Tutor"}
        eyebrow="Learn"
        description={
          blocked
            ? "Credit cap reached for this session."
            : `Step ${currentIndex + 1} of ${session.outline.length}${session.outline[currentIndex]?.title ? ` · ${session.outline[currentIndex].title}` : ""}`
        }
      />
      {notice ? (
        <Card data-testid="tutor-notice">
          <p className="text-body-md text-foreground">{notice}</p>
        </Card>
      ) : null}
      {blocked ? (
        <Card data-testid="tutor-credit-blocked" className="border-status-review-border bg-status-review-bg">
          <p className="text-body-md text-foreground">
            Credit cap reached. Teaching actions that call the model stay off. A check already on screen can still be answered or skipped.
          </p>
        </Card>
      ) : null}
      {ended ? (
        <Card data-testid="tutor-ended">
          <p className="text-body-md text-foreground">This session ended after it sat idle. Start the topic again to continue.</p>
        </Card>
      ) : null}
      <div className="grid grid-cols-1 items-start gap-lg xl:grid-cols-[16rem_minmax(0,1fr)]">
        <ProgressRail
          steps={session.outline.map((step, index) => ({
            id: step.id,
            label: step.title || `Step ${index + 1}`,
          }))}
          currentIndex={currentIndex}
        />
        <div className="mx-auto grid w-full min-w-0 max-w-reading grid-cols-1 items-start gap-lg xl:grid-cols-[minmax(0,1fr)_min(18rem,36%)]">
          {session.current_chunk ? (
            <Card>
              <div ref={chunkBodyRef}>
              {!session.ai_available ? (
                <p className="mb-sm text-body-sm text-text-muted" data-testid="tutor-ai-unavailable">
                  AI explanations unavailable — add a provider in Settings.
                </p>
              ) : null}
              <ContentChunk
                key={`${session.current_chunk.id}-${session.step}`}
                markdown={session.current_chunk.text}
                data-testid="tutor-chunk"
                header={
                  <ProvenanceBadge provenance={asProvenance(session.current_chunk.provenance)} />
                }
              />
              </div>
            </Card>
          ) : (
            <EmptyState title="No chunk" message="This session has no current passage." />
          )}
          {session.current_chunk ? (
            <SourceSnippet
              anchor={sourceSnippet.anchor}
              anchorLoading={sourceSnippet.anchorLoading}
              imageUrl={sourceSnippet.imageUrl}
              imageLoading={sourceSnippet.imageLoading}
              imageError={sourceSnippet.imageError}
              onOpenPage={async () => {
                if (!sourceSnippet.sourceId || !sourceSnippet.page) return;
                const url = await fetchSourcePageObjectUrl(sourceSnippet.sourceId, sourceSnippet.page);
                window.open(url, "_blank", "noopener,noreferrer");
              }}
              onShowText={() => chunkBodyRef.current?.scrollIntoView({ behavior: "smooth", block: "start" })}
              data-testid="tutor-source-snippet"
            />
          ) : null}

          {session.phase === "teaching" && !ended ? (
            <div className="flex flex-col gap-sm">
              <ActionBar>
                <Button
                  data-testid="tutor-got-it"
                  disabled={blocked || busy}
                  onClick={() =>
                    run(() =>
                      tutorAct(session.session_id, {
                        action: "got_it",
                        action_id: actionId("got"),
                        expected_step: session.step,
                      }),
                    )
                  }
                >
                  Got it
                </Button>
                <Button
                  variant="secondary"
                  data-testid="tutor-go-deeper"
                  disabled={blocked || depthCapped || busy}
                  onClick={() =>
                    run(() =>
                      tutorAct(session.session_id, {
                        action: "go_deeper",
                        action_id: actionId("deep"),
                        expected_step: session.step,
                      }),
                    )
                  }
                >
                  Go deeper
                </Button>
                <Button
                  variant="secondary"
                  data-testid="tutor-explain"
                  disabled={blocked || busy}
                  onClick={() =>
                    run(() =>
                      tutorAct(session.session_id, {
                        action: "explain_differently",
                        action_id: actionId("explain"),
                        expected_step: session.step,
                      }),
                    )
                  }
                >
                  Explain differently
                </Button>
                <Button
                  variant="quiet"
                  data-testid="tutor-skip-topic"
                  disabled={busy}
                  onClick={() => setConfirm("skip_topic")}
                >
                  Skip topic
                </Button>
              </ActionBar>
              {busy ? (
                <p
                  role="status"
                  className="inline-flex items-center gap-xs text-body-md font-medium text-primary"
                  data-testid="tutor-busy"
                >
                  <Icon name="progress_activity" size="sm" className="motion-safe:animate-spin" />
                  Preparing the next step…
                </p>
              ) : (
                <p className="text-body-md text-text-muted">
                  Choose <strong className="font-semibold text-foreground">Got it</strong> when this makes sense. Not
                  clear yet? Go deeper, or ask for a different explanation.
                </p>
              )}
              {depthCapped ? (
                <p className="text-body-sm text-text-muted" data-testid="tutor-deeper-cap">
                  You&apos;ve gone as deep as this step allows. More depth unlocks on the next step.
                </p>
              ) : null}
              {session.suggest_move_on ? (
                <p className="text-body-sm text-text-muted">This step has been explained enough times. Move on when you&apos;re ready.</p>
              ) : null}
            </div>
          ) : null}

          {activeQuestion && !ended ? (
            <Card data-testid={application ? "tutor-application" : "tutor-check"}>
              <QuestionCard
                stem={activeQuestion.stem}
                kind={activeQuestion.kind}
                cognitiveLevel={activeQuestion.cognitive_level}
                grounding={activeQuestion.grounding}
              >
                <ProvenanceBadge
                  provenance={asProvenance(session.pending_check?.provenance ?? session.current_chunk?.provenance)}
                />
                {session.pending_check?.is_reteach_followup ? (
                  <p className="text-body-sm text-text-muted" data-testid="tutor-reteach">
                    Fresh check after the reteach. Same passage.
                  </p>
                ) : null}
                {options.length > 0 ? (
                  <OptionList options={options} value={selected} onChange={setSelected} data-testid="tutor-options" />
                ) : (
                  <AnswerEditor value={written} onChange={(event) => setWritten(event.target.value)} />
                )}
                <ActionBar>
                  <Button
                    data-testid="tutor-answer"
                    disabled={options.length > 0 ? !selected : written.trim().length === 0}
                    onClick={() =>
                      run(() =>
                        tutorAnswer(session.session_id, {
                          action_id: actionId("answer"),
                          expected_step: session.step,
                          question_id: activeQuestion.id,
                          selected_option: selected ?? undefined,
                          answer_text: options.length > 0 ? undefined : written,
                        }),
                      )
                    }
                  >
                    Submit answer
                  </Button>
                  {question ? (
                    <Button variant="quiet" data-testid="tutor-skip-check" onClick={() => setConfirm("skip_check")}>
                      Skip this check
                    </Button>
                  ) : null}
                </ActionBar>
              </QuestionCard>
            </Card>
          ) : null}

          {session.feedback ? (
            <div data-testid="tutor-feedback">
              <FeedbackPanel
                score={session.feedback.score}
                verdict={session.feedback.score >= 0.7 ? "correct" : session.feedback.score >= 0.4 ? "partial" : "incorrect"}
                citations={{ type: session.feedback.provenance ?? undefined }}
              />
              <ProvenanceBadge provenance={asProvenance(session.feedback.provenance)} />
            </div>
          ) : null}

          {session.phase === "gate_failed" ? (
            <div data-testid="tutor-gate-fail">
              <ResultCard sourceTitle="Tutor" topicTitle="Application gate">
                The mean of the latest check scores is below the threshold. The topic stays marked for review. Run it again when you want another pass.
              </ResultCard>
              <ActionBar>
                <Button
                  data-testid="tutor-restart"
                  onClick={() =>
                    run(() =>
                      restartTutorSession(session.session_id, {
                        action_id: actionId("restart"),
                        expected_step: session.step,
                      }),
                    )
                  }
                >
                  Run topic again
                </Button>
                <Button variant="secondary" onClick={() => router.push(`${basePath}/tutor/`)}>
                  Back to topics
                </Button>
              </ActionBar>
            </div>
          ) : null}

          {session.phase === "topic_done" ? (
            <div data-testid="tutor-topic-done">
              <ResultCard sourceTitle="Tutor" topicTitle="Topic complete">
                This run is finished. {session.needs_review ? "The topic still needs review." : "The application gate passed."}
              </ResultCard>
            </div>
          ) : null}

          <Card className="flex flex-col gap-md">
            <div>
              <h2 className="font-heading text-headline-sm text-foreground">Ask the tutor</h2>
              <p className="text-body-md text-text-muted">
                Stuck on something in this step? Ask in your own words. Press Enter to send, Shift+Enter for a new line.
              </p>
            </div>
            <MessageList
              messages={messages}
              data-testid="tutor-messages"
              emptyHint="No questions yet. Try “Can you give me an example?”"
              onRetry={() => {
                if (failedChat) void sendChat(failedChat);
              }}
            />
            <Textarea
              label="Your question"
              value={chatText}
              disabled={chatBusy || blocked || ended}
              data-testid="tutor-chat"
              placeholder="Ask a question about this step…"
              onChange={(event) => setChatText(event.target.value)}
              onKeyDown={(event) => {
                if (event.key === "Enter" && !event.shiftKey && !event.nativeEvent.isComposing) {
                  event.preventDefault();
                  if (chatText.trim()) void sendChat(chatText);
                }
              }}
            />
            <Button
              className="self-end"
              data-testid="tutor-chat-send"
              disabled={chatBusy || blocked || ended || chatText.trim().length === 0}
              onClick={() => void sendChat(chatText)}
            >
              <Icon name="send" size="sm" />
              {chatBusy ? "Thinking…" : "Send"}
            </Button>
          </Card>
        </div>
      </div>

      <Modal
        open={confirm !== null}
        title={confirm === "skip_check" ? "Skip this check?" : "Skip this topic?"}
        onClose={() => setConfirm(null)}
        data-testid="tutor-confirm"
      >
        <p className="mb-md text-body-md text-text-muted">
          {confirm === "skip_check"
            ? "Skipping writes a zero for this check. It does not reteach the chunk."
            : "Skipping leaves this topic. The session stays saved."}
        </p>
        <ActionBar>
          <Button variant="secondary" onClick={() => setConfirm(null)}>
            Cancel
          </Button>
          <Button
            data-testid="tutor-confirm-yes"
            onClick={() => {
              const kind = confirm;
              setConfirm(null);
              if (!kind) return;
              void run(() =>
                tutorAct(session.session_id, {
                  action: kind,
                  action_id: actionId(kind),
                  expected_step: session.step,
                }),
              );
            }}
          >
            Confirm
          </Button>
        </ActionBar>
      </Modal>
    </section>
  );
}
