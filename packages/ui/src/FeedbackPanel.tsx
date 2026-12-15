import type { ReactNode } from "react";
import { motion } from "framer-motion";

import { Button } from "./Button";
import { ContentChunk, InlineMarkdown } from "./ContentChunk";
import { Icon } from "./Icon";
import { ScoreBadge, verdictStyle } from "./ScoreBadge";
import { cn } from "./cn";
import { motionBase } from "./motion";

export interface FeedbackPanelProps {
  score: number;
  verdict: string;
  corrections?: string[];
  additions?: string[];
  missingPoints?: string[];
  modelAnswer?: string | null;
  citations?: {
    type?: string;
    chunk_ids?: string[];
    url?: string;
    excerpt?: string;
  };
  lowConfidence?: boolean;
  onOverride?: () => void;
  className?: string;
  "data-testid"?: string;
}

function Section({
  icon,
  title,
  tone,
  children,
}: {
  icon: string;
  title: string;
  tone: string;
  children: ReactNode;
}) {
  return (
    <section className="flex flex-col gap-sm">
      <h3 className={cn("flex items-center gap-xs text-label-md font-bold uppercase tracking-wide", tone)}>
        <Icon name={icon} size="sm" />
        {title}
      </h3>
      {children}
    </section>
  );
}

function PointList({ items }: { items: string[] }) {
  return (
    <ul className="flex flex-col gap-sm text-body-lg leading-relaxed text-foreground">
      {items.map((item) => (
        <li key={item} className="flex gap-sm">
          <span aria-hidden="true" className="mt-[0.7em] h-1.5 w-1.5 shrink-0 rounded-full bg-text-subtle" />
          <span className="min-w-0">
            <InlineMarkdown text={item} />
          </span>
        </li>
      ))}
    </ul>
  );
}

export function FeedbackPanel({
  score,
  verdict,
  corrections = [],
  additions = [],
  missingPoints = [],
  modelAnswer,
  citations,
  lowConfidence,
  onOverride,
  className,
  ...props
}: FeedbackPanelProps) {
  const style = verdictStyle(verdict, score);
  const missed = [...additions, ...missingPoints];
  const online = citations?.type === "online" || Boolean(citations?.url);

  return (
    <motion.section
      data-testid={props["data-testid"]}
      initial={{ opacity: 0, y: 12 }}
      animate={{ opacity: 1, y: 0 }}
      transition={motionBase}
      className={cn("overflow-hidden rounded-card border border-border bg-surface shadow-sm", className)}
    >
      <header className={cn("flex flex-wrap items-center gap-md border-b px-md py-sm", style.soft)}>
        <motion.span
          initial={{ scale: 0.5, opacity: 0 }}
          animate={{ scale: 1, opacity: 1 }}
          transition={{ type: "spring", stiffness: 380, damping: 18, delay: 0.1 }}
          className={cn("inline-flex", style.text)}
        >
          <Icon name={style.icon} size="lg" />
        </motion.span>
        <ScoreBadge score={score} verdict={verdict} data-testid="score-badge" className="bg-surface" />
        {lowConfidence ? (
          <span
            className="inline-flex items-center gap-xs text-label-md font-semibold text-status-review"
            data-testid="low-confidence"
          >
            <Icon name="help" size="sm" />
            The AI was unsure about this grade
          </span>
        ) : null}
        {onOverride ? (
          <Button variant="secondary" size="sm" className="ml-auto" onClick={onOverride} data-testid="override-grade">
            I was actually right
          </Button>
        ) : null}
      </header>

      <div className="flex flex-col gap-lg p-md">
        {corrections.length ? (
          <Section icon="error" title="What to fix" tone="text-status-weak">
            <PointList items={corrections} />
          </Section>
        ) : null}
        {missed.length ? (
          <Section icon="lightbulb" title="What you missed" tone="text-status-review">
            <PointList items={missed} />
          </Section>
        ) : null}
        {modelAnswer ? (
          <Section icon="workspace_premium" title="Model answer" tone="text-primary">
            <div className="rounded-md border border-primary-border bg-primary-subtle p-md" data-testid="model-answer">
              <ContentChunk markdown={modelAnswer} size="lg" className="motion-safe:animate-none" />
            </div>
          </Section>
        ) : null}
        {online && citations?.url ? (
          <Section icon="link" title="Source" tone="text-text-muted">
            <a
              href={citations.url}
              target="_blank"
              rel="noopener noreferrer"
              data-testid="citations"
              className="break-all text-body-md font-medium text-primary underline underline-offset-2"
            >
              {citations.url}
            </a>
            {citations.excerpt ? <p className="text-body-md text-text-muted">{citations.excerpt}</p> : null}
          </Section>
        ) : null}
      </div>
    </motion.section>
  );
}
