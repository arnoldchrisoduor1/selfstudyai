import { useCallback, useEffect, useMemo, useState } from "react";
import { motion } from "framer-motion";
import { useRouter } from "next/router";

import { AnswerEditor } from "@self-study/ui/AnswerEditor";
import { BurstProgress } from "@self-study/ui/BurstProgress";
import { Button } from "@self-study/ui/Button";
import { EmptyState } from "@self-study/ui/EmptyState";
import { ErrorState } from "@self-study/ui/ErrorState";
import { FeedbackPanel } from "@self-study/ui/FeedbackPanel";
import { Icon } from "@self-study/ui/Icon";
import { QuestionSkeleton } from "@self-study/ui/LoadingSkeletons";
import { SourceSnippet } from "@self-study/ui/SourceSnippet";
import { OptionList } from "@self-study/ui/OptionList";
import { QuestionCard } from "@self-study/ui/QuestionCard";
import { useToast } from "@self-study/ui/useToast";

import {
  buryCard,
  deleteSavedQuestion,
  endSession,
  fetchBurst,
  flagQuestion,
  getSavedQuestionByQuestion,
  listFlags,
  overrideGrade,
  previewIntervals,
  saveQuestion,
  submitAnswer,
  toggleGold,
  type AnswerResponse,
  type BurstResponse,
  type QuestionPublic,
  type RatingIntervals,
} from "@/lib/api-client";
import { setActiveSessionId } from "@/lib/active-session";
import { basePath } from "@/lib/nav";
import { useChunkSourceSnippet } from "@/hooks/useChunkSourceSnippet";

export interface StudySessionSectionProps {
  sessionId: string;
}

export function StudySessionSection({ sessionId }: StudySessionSectionProps) {
  const { push } = useToast();
  const router = useRouter();

  useEffect(() => {
    setActiveSessionId(sessionId);
  }, [sessionId]);
  const [burst, setBurst] = useState<BurstResponse | null>(null);
  const [status, setStatus] = useState<"loading" | "ready" | "error">("loading");
  const [selected, setSelected] = useState<string | null>(null);
  const [written, setWritten] = useState("");
  const [feedback, setFeedback] = useState<AnswerResponse | null>(null);
  const [summary, setSummary] = useState(false);
  const [localAnswered, setLocalAnswered] = useState<string[]>([]);
  const [scores, setScores] = useState<number[]>([]);
  const [activeId, setActiveId] = useState<string | null>(null);
  const [startedAt, setStartedAt] = useState(() => Date.now());
  const [ratingsOn, setRatingsOn] = useState(false);
  const [intervals, setIntervals] = useState<RatingIntervals | null>(null);
  const feedbackChunkId = feedback?.question.citations?.chunk_ids?.[0] ?? null;
  const feedbackQuestionId = feedback?.question.id ?? null;
  const [savedId, setSavedId] = useState<string | null>(null);

  useEffect(() => {
    setSavedId(null);
    if (!feedbackQuestionId) return;
    let live = true;
    getSavedQuestionByQuestion(feedbackQuestionId)
      .then((row) => live && setSavedId(row?.id ?? null))
      .catch(() => undefined);
    return () => {
      live = false;
    };
  }, [feedbackQuestionId]);

  async function toggleSaved() {
    if (!feedback) return;
    try {
      if (savedId) {
        await deleteSavedQuestion(savedId);
        setSavedId(null);
        push("Removed from saved questions", "success");
      } else {
        const row = await saveQuestion({
          question_id: feedback.question.id,
          session_id: sessionId,
          user_answer: feedback.attempt.selected_option ?? feedback.attempt.answer_text ?? undefined,
          correct: feedback.attempt.verdict === "correct",
        });
        setSavedId(row.id);
        push("Saved for later", "success");
      }
    } catch {
      push("Could not update saved questions", "error");
    }
  }
  const sourceSnippet = useChunkSourceSnippet(feedbackChunkId);

  const loadBurst = useCallback(() => {
    setStatus("loading");
    fetchBurst(sessionId)
      .then((next) => {
        setBurst(next);
        setLocalAnswered(next.answered_ids);
        setScores([]);
        setActiveId(null);
        setSelected(null);
        setWritten("");
        setFeedback(null);
        setSummary(false);
        setStartedAt(Date.now());
        setStatus("ready");
        if (next.partial_error) push(next.partial_error, "warning");
      })
      .catch(() => setStatus("error"));
  }, [sessionId, push]);

  useEffect(() => {
    loadBurst();
  }, [loadBurst]);

  useEffect(() => {
    listFlags()
      .then((body) => setRatingsOn(body.flags.flashcard_ratings === true))
      .catch(() => setRatingsOn(false));
  }, []);

  const unanswered = useMemo(() => {
    if (!burst) return [] as QuestionPublic[];
    const answered = new Set(localAnswered);
    return burst.questions.filter((q) => !answered.has(q.id));
  }, [burst, localAnswered]);

  const current = useMemo(() => {
    if (!burst) return null;
    if (feedback && activeId) {
      return burst.questions.find((q) => q.id === activeId) ?? null;
    }
    return unanswered[0] ?? null;
  }, [burst, feedback, activeId, unanswered]);

  const answeredCount = localAnswered.length;
  const quizTotal = burst?.session.burst_size ?? burst?.questions.length ?? 0;
  const quizOverallCurrent = answeredCount;

  useEffect(() => {
    if (!ratingsOn || !current || feedback) {
      setIntervals(null);
      return;
    }
    let cancelled = false;
    setIntervals(null);
    previewIntervals(sessionId, current.id)
      .then((body) => {
        if (!cancelled) setIntervals(body.intervals);
      })
      .catch(() => {
        if (!cancelled) setIntervals(null);
      });
    return () => {
      cancelled = true;
    };
  }, [ratingsOn, current, feedback, sessionId]);

  async function onSubmit(rating?: string) {
    if (!current) return;
    try {
      const result = await submitAnswer(sessionId, {
        question_id: current.id,
        selected_option: current.kind === "mcq" ? selected ?? undefined : undefined,
        answer_text: current.kind === "written" ? written : undefined,
        time_taken_ms: Date.now() - startedAt,
        rating,
      });
      setActiveId(current.id);
      setFeedback(result);
      setScores((prev) => [...prev, result.attempt.score]);
      setLocalAnswered((prev) => (prev.includes(current.id) ? prev : [...prev, current.id]));
    } catch {
      push("Could not submit answer", "error");
    }
  }

  async function onOverride() {
    if (!feedback) return;
    try {
      const attempt = await overrideGrade(sessionId, feedback.attempt.id, { verdict: "correct" });
      setFeedback({ ...feedback, attempt });
      push("Grade overridden", "success");
    } catch {
      push("Could not override grade", "error");
    }
  }

  async function onBury() {
    if (!current) return;
    try {
      await buryCard(current.id);
      setLocalAnswered((prev) => (prev.includes(current.id) ? prev : [...prev, current.id]));
      push("Hidden until tomorrow", "success");
      nextQuestion();
    } catch {
      push("Could not bury card", "error");
    }
  }

  function nextQuestion() {
    const total = burst?.questions.length ?? 0;
    const answered = localAnswered.length;
    setFeedback(null);
    setActiveId(null);
    setSelected(null);
    setWritten("");
    setStartedAt(Date.now());
    if (answered >= total) {
      setSummary(true);
    }
  }

  async function nextBurst() {
    loadBurst();
  }

  async function finish() {
    try {
      await endSession(sessionId);
      setActiveSessionId(null);
      push("Session ended", "success");
      void router.push(`${basePath}/study/`);
    } catch {
      push("Could not end session", "error");
    }
  }

  useEffect(() => {
    if (!current || feedback || current.kind !== "mcq") return;
    const question = current;
    function onKeyDown(event: globalThis.KeyboardEvent) {
      if (event.target instanceof HTMLTextAreaElement || event.target instanceof HTMLInputElement) return;
      const choices = Array.isArray(question.options) ? question.options : [];
      if (event.key >= "1" && event.key <= "9") {
        const index = Number(event.key) - 1;
        if (index < choices.length) setSelected(choices[index] ?? null);
      }
    }
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [current, feedback]);

  if (status === "loading") return <QuestionSkeleton label="Loading your questions" />;
  if (status === "error") {
    return (
      <section data-testid="study-session">
        <ErrorState title="Session unavailable" message="We couldn't load your questions. Check your connection and try again." onRetry={loadBurst} />
      </section>
    );
  }
  if (!burst) return null;

  if (summary) {
    const total = burst.questions.length;
    const correct = scores.filter((score) => score >= 0.7).length;
    const average = scores.length ? Math.round((scores.reduce((sum, score) => sum + score, 0) / scores.length) * 100) : null;
    return (
      <motion.section
        initial={{ opacity: 0, y: 16 }}
        animate={{ opacity: 1, y: 0 }}
        transition={{ duration: 0.25 }}
        className="flex max-w-3xl flex-col gap-lg rounded-card border border-border bg-surface p-lg shadow-sm"
        data-testid="burst-summary"
      >
        <div className="flex items-center gap-md">
          <motion.span
            initial={{ scale: 0.4, rotate: -20 }}
            animate={{ scale: 1, rotate: 0 }}
            transition={{ type: "spring", stiffness: 300, damping: 14, delay: 0.1 }}
            className="inline-flex h-14 w-14 items-center justify-center rounded-full bg-status-strong-bg text-status-strong"
          >
            <Icon name="check_circle" size="lg" />
          </motion.span>
          <div>
            <h1 className="font-heading text-headline-lg font-semibold text-foreground">Question set complete</h1>
            <p className="text-body-lg text-text-muted">
              You answered {total} question{total === 1 ? "" : "s"}.
            </p>
          </div>
        </div>
        {average != null ? (
          <div className="grid grid-cols-2 gap-md">
            <div className="rounded-md border border-border bg-surface-dim p-md">
              <p className="text-headline-lg font-bold text-foreground">
                {correct}/{scores.length}
              </p>
              <p className="text-body-md text-text-muted">answered well</p>
            </div>
            <div className="rounded-md border border-border bg-surface-dim p-md">
              <p className="text-headline-lg font-bold text-foreground">{average}%</p>
              <p className="text-body-md text-text-muted">average score</p>
            </div>
          </div>
        ) : null}
        <div className="flex flex-wrap gap-md">
          <Button onClick={nextBurst} data-testid="next-burst">
            Next set of questions
            <Icon name="arrow_forward" size="sm" />
          </Button>
          <Button variant="secondary" onClick={finish} data-testid="end-session">
            Finish for today
          </Button>
        </div>
      </motion.section>
    );
  }

  if (!current) {
    return (
      <section className="flex flex-col gap-md" data-testid="study-session">
        <EmptyState
          title="Nothing to practise right now"
          message="No questions are due and none could be generated. Try again, or pick different topics."
          data-testid="empty-state"
        />
        <Button onClick={loadBurst} data-testid="retry-burst">
          Retry
        </Button>
      </section>
    );
  }

  const options = Array.isArray(current.options) ? current.options : [];

  return (
    <section className="flex w-full max-w-3xl flex-col gap-lg" data-testid="study-session">
      <BurstProgress
        current={Math.min(answeredCount, burst.questions.length)}
        total={burst.questions.length}
        overallCurrent={quizOverallCurrent}
        overallTotal={quizTotal > 1 ? quizTotal : undefined}
        showStepDots={quizTotal > 1 && quizTotal <= 20}
        data-testid="burst-progress"
      />
      <motion.div
        key={current.id}
        initial={{ opacity: 0, x: 24 }}
        animate={{ opacity: 1, x: 0 }}
        transition={{ duration: 0.25, ease: [0.2, 0, 0, 1] }}
        className="flex flex-col gap-lg"
      >
      <QuestionCard
        stem={current.stem}
        kind={current.kind}
        cognitiveLevel={current.cognitive_level}
        grounding={current.grounding}
        data-testid="question-card"
      >
        {!feedback && current.kind === "mcq" ? (
          <OptionList
            options={options}
            value={selected}
            onChange={setSelected}
            showShortcuts
            data-testid="option-list"
          />
        ) : null}
        {!feedback && current.kind === "written" ? (
          <AnswerEditor
            value={written}
            onChange={(event) => setWritten(event.target.value)}
            data-testid="answer-editor"
          />
        ) : null}
        {feedback ? (
          <div className="rounded-md border border-border bg-surface-dim p-md" data-testid="your-answer">
            <p className="text-label-md font-semibold uppercase tracking-wide text-text-muted">Your answer</p>
            <p className="mt-xs whitespace-pre-wrap text-body-lg text-foreground">
              {(current.kind === "mcq" ? selected : written) || "—"}
            </p>
          </div>
        ) : null}
      </QuestionCard>

      {!feedback ? (
        ratingsOn ? (
          <div className="flex flex-col gap-sm">
            <p className="text-body-sm text-text-muted">
              How well did you know this? Your choice sets when the card returns (days shown on each
              button).
            </p>
            <div className="flex flex-wrap gap-md">
              {(
                [
                  {
                    id: "again" as const,
                    label: "Forgot",
                    hint: "Blank or wrong — show again soon",
                  },
                  {
                    id: "hard" as const,
                    label: "Hard",
                    hint: "Got it with struggle — shorter wait",
                  },
                  {
                    id: "good" as const,
                    label: "Got it",
                    hint: "Normal recall — standard wait",
                  },
                  {
                    id: "easy" as const,
                    label: "Too easy",
                    hint: "Effortless — longer wait",
                  },
                ] as const
              ).map((rating) => (
                <Button
                  key={rating.id}
                  title={rating.hint}
                  onClick={() => onSubmit(rating.id)}
                  data-testid={`rate-${rating.id}`}
                  disabled={
                    !intervals || (current.kind === "mcq" ? !selected : written.trim().length === 0)
                  }
                >
                  <span className="flex flex-col items-start gap-xs text-left">
                    <span>
                      {rating.label}
                      {intervals ? ` · ${intervals[rating.id]}d` : ""}
                    </span>
                    <span className="text-label-sm font-normal opacity-80">{rating.hint}</span>
                  </span>
                </Button>
              ))}
              <Button
                variant="secondary"
                title="Hide this card until later today"
                onClick={onBury}
                data-testid="bury-card"
              >
                <span className="flex flex-col items-start gap-xs text-left">
                  <span>Skip for now</span>
                  <span className="text-label-sm font-normal opacity-80">
                    Hide until later today
                  </span>
                </span>
              </Button>
            </div>
          </div>
        ) : (
          <Button
            onClick={() => onSubmit()}
            data-testid="submit-answer"
            disabled={current.kind === "mcq" ? !selected : written.trim().length === 0}
          >
            Check answer
          </Button>
        )
      ) : (
        <>
          <FeedbackPanel
            score={feedback.attempt.score}
            verdict={feedback.attempt.verdict}
            corrections={feedback.attempt.feedback.corrections}
            additions={feedback.attempt.feedback.additions}
            missingPoints={feedback.attempt.feedback.missing_points}
            modelAnswer={
              feedback.attempt.feedback.model_answer ??
              feedback.question.model_answer ??
              feedback.question.explanation
            }
            citations={feedback.question.citations}
            lowConfidence={feedback.low_confidence}
            onOverride={
              feedback.attempt.graded_by !== "manual_override" ? onOverride : undefined
            }
            data-testid="feedback-panel"
          />
          <SourceSnippet
            anchor={sourceSnippet.anchor}
            anchorLoading={sourceSnippet.anchorLoading}
            imageUrl={sourceSnippet.imageUrl}
            imageLoading={sourceSnippet.imageLoading}
            imageError={sourceSnippet.imageError}
            data-testid="quiz-source-snippet"
          />
          <div className="flex flex-wrap gap-md">
            <Button
              variant="quiet"
              data-testid="save-question"
              aria-pressed={savedId !== null}
              onClick={() => void toggleSaved()}
            >
              <Icon name={savedId ? "bookmark_added" : "bookmark_add"} size="sm" />
              {savedId ? "Saved" : "Save for later"}
            </Button>
            <Button
              variant="quiet"
              data-testid="flag-question"
              onClick={async () => {
                try {
                  await flagQuestion(current.id);
                  push("Thanks — we'll review this question", "warning");
                } catch {
                  push("Could not report the question", "error");
                }
              }}
            >
              <Icon name="flag" size="sm" />
              Report a problem
            </Button>
            <Button
              variant="secondary"
              data-testid="mark-gold"
              onClick={async () => {
                try {
                  await toggleGold(current.id, true);
                  push("Pinned as a key question", "success");
                } catch {
                  push("Could not pin the question", "error");
                }
              }}
            >
              <Icon name="star" size="sm" />
              Pin as key question
            </Button>
            <Button
              type="button"
              className="ml-auto"
              onClick={() => nextQuestion()}
              data-testid="next-question"
            >
              Continue
              <Icon name="arrow_forward" size="sm" />
            </Button>
          </div>
        </>
      )}
      </motion.div>
    </section>
  );
}
