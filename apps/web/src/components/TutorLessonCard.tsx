import { useEffect, useState, type ReactNode } from "react";

import { Badge } from "@self-study/ui/Badge";
import { ContentChunk, InlineMarkdown } from "@self-study/ui/ContentChunk";
import { Icon } from "@self-study/ui/Icon";
import { cn } from "@self-study/ui/cn";

import type { TutorLessonCard as Lesson } from "@/lib/api-client";

type Tone = "info" | "example" | "warn" | "prereq" | "web";

const tones: Record<Tone, string> = {
  info: "border-primary-border bg-primary-subtle",
  example: "border-status-strong-border bg-status-strong-bg/50",
  warn: "border-status-review-border bg-status-review-bg",
  prereq: "border-border bg-muted/50",
  web: "border-border bg-surface-dim",
};

function Callout({
  icon,
  title,
  tone,
  delay,
  testId,
  children,
}: {
  icon: string;
  title: string;
  tone: Tone;
  delay: number;
  testId: string;
  children: ReactNode;
}) {
  return (
    <aside
      data-testid={testId}
      style={{ animationDelay: `${delay}ms` }}
      className={cn(
        "flex flex-col gap-xs rounded-md border p-md motion-safe:animate-[callout-in_360ms_cubic-bezier(0.16,1,0.3,1)_both]",
        tones[tone],
      )}
    >
      <h3 className="flex items-center gap-xs text-label-md font-bold uppercase tracking-wide text-foreground">
        <Icon name={icon} size="sm" />
        {title}
      </h3>
      <div className="text-body-md leading-relaxed text-foreground">{children}</div>
    </aside>
  );
}

function safeUrl(url: string): string | null {
  try {
    const parsed = new URL(url);
    return parsed.protocol === "http:" || parsed.protocol === "https:" ? parsed.toString() : null;
  } catch {
    return null;
  }
}

export function TutorLessonCard({
  lesson,
  fallbackText,
  supplemented,
  resetKey,
  footer,
  notice,
}: {
  lesson: Lesson | null | undefined;
  fallbackText: string;
  supplemented: boolean;
  resetKey: string;
  footer?: ReactNode;
  notice?: ReactNode;
}) {
  const [caveatDismissed, setCaveatDismissed] = useState(false);
  useEffect(() => setCaveatDismissed(false), [resetKey]);

  const caveat = lesson
    ? lesson.source === "extractive"
      ? "This summary was pulled straight from your source, not rewritten by AI. Check the source pages on the right for the full detail."
      : "This summary is AI-written. Double-check key facts against the source pages."
    : null;

  return (
    <section
      aria-label="Lesson"
      data-testid="tutor-lesson"
      className="flex max-h-[calc(100vh-11rem)] min-h-[16rem] flex-col overflow-hidden rounded-lg border border-border bg-surface text-foreground"
    >
      <div key={resetKey} data-testid="tutor-chunk" className="flex min-h-0 flex-1 flex-col gap-md overflow-y-auto p-md">
        {notice}
        <header className="flex flex-wrap items-center gap-sm">
          <Badge label="Lesson summary" tone="neutral" />
          {supplemented ? <Badge label="Includes extra context" tone="review" /> : null}
          {lesson ? <Badge label={lesson.source === "ai" ? "AI summary" : "Extracted summary"} tone="neutral" /> : null}
        </header>
        {caveat && !caveatDismissed ? (
          <div
            role="status"
            data-testid="tutor-caveat"
            className="flex items-start gap-sm rounded-md border border-status-review-border bg-status-review-bg p-sm motion-safe:animate-[callout-in_300ms_ease-out_both]"
          >
            <Icon name="info" size="sm" className="text-status-review" />
            <p className="min-w-0 flex-1 text-body-sm text-foreground">{caveat}</p>
            <button
              type="button"
              aria-label="Dismiss note"
              onClick={() => setCaveatDismissed(true)}
              className="cursor-pointer rounded p-0.5 text-text-muted hover:bg-muted"
            >
              <Icon name="close" size="sm" />
            </button>
          </div>
        ) : null}

        {lesson ? (
          <>
            {lesson.title ? <h2 className="font-heading text-headline-sm text-foreground">{lesson.title}</h2> : null}
            <ContentChunk markdown={lesson.summary} />
            {lesson.key_points.length > 0 ? (
              <ul className="flex flex-col gap-sm" data-testid="tutor-key-points">
                {lesson.key_points.map((point) => (
                  <li key={point} className="flex gap-sm text-body-lg leading-relaxed">
                    <Icon name="check_circle" size="sm" className="mt-1 text-status-strong" />
                    <span className="min-w-0">
                      <InlineMarkdown text={point} />
                    </span>
                  </li>
                ))}
              </ul>
            ) : null}
            {lesson.must_know.length > 0 ? (
              <div data-testid="tutor-must-know" className="flex flex-col gap-xs">
                <p className="text-label-md font-semibold uppercase tracking-wide text-text-muted">Must know</p>
                <div className="flex flex-wrap gap-xs">
                  {lesson.must_know.map((term) => (
                    <span key={term} className="rounded-full border border-primary-border bg-primary-subtle px-sm py-0.5 text-body-sm font-medium text-foreground">
                      {term}
                    </span>
                  ))}
                </div>
              </div>
            ) : null}
            <div className="flex flex-col gap-sm">
              {lesson.prerequisite ? (
                <Callout icon="flag" title="Prerequisite" tone="prereq" delay={0} testId="tutor-callout-prerequisite">
                  <InlineMarkdown text={lesson.prerequisite} />
                </Callout>
              ) : null}
              {lesson.did_you_know ? (
                <Callout icon="lightbulb" title="Did you know?" tone="info" delay={80} testId="tutor-callout-dyk">
                  <InlineMarkdown text={lesson.did_you_know} />
                </Callout>
              ) : null}
              {lesson.example ? (
                <Callout icon="public" title="Real-world example" tone="example" delay={160} testId="tutor-callout-example">
                  <InlineMarkdown text={lesson.example} />
                </Callout>
              ) : null}
              {lesson.pitfall ? (
                <Callout icon="warning" title="Watch out" tone="warn" delay={240} testId="tutor-callout-pitfall">
                  <InlineMarkdown text={lesson.pitfall} />
                </Callout>
              ) : null}
              {lesson.web_notes.map((note, index) => {
                const href = safeUrl(note.url);
                return (
                  <Callout key={note.url || index} icon="language" title="From the web" tone="web" delay={320 + index * 80} testId="tutor-callout-web">
                    <p className="font-medium">{note.title}</p>
                    <p className="text-text-muted">
                      <InlineMarkdown text={note.summary} />
                    </p>
                    {href ? (
                      <a
                        href={href}
                        target="_blank"
                        rel="noopener noreferrer"
                        className="break-all text-body-sm font-medium text-primary underline underline-offset-2"
                      >
                        {href}
                      </a>
                    ) : null}
                  </Callout>
                );
              })}
            </div>
          </>
        ) : (
          <ContentChunk markdown={fallbackText} />
        )}
      </div>
      {footer ? <div className="sticky bottom-0 border-t border-border bg-surface p-md">{footer}</div> : null}
    </section>
  );
}
