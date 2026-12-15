import type { ReactNode } from "react";

import { Badge } from "./Badge";
import { InlineMarkdown } from "./ContentChunk";
import { cn } from "./cn";

export interface QuestionCardProps {
  stem: string;
  kind: string;
  cognitiveLevel: string;
  grounding: string;
  children?: ReactNode;
  className?: string;
  "data-testid"?: string;
}

const KIND_LABELS: Record<string, string> = {
  mcq: "Multiple choice",
  written: "Written answer",
};

function titleCase(value: string): string {
  const text = value.replace(/[_-]+/g, " ").trim();
  return text ? text.charAt(0).toUpperCase() + text.slice(1) : text;
}

export function QuestionCard({
  stem,
  kind,
  cognitiveLevel,
  grounding,
  children,
  className,
  ...props
}: QuestionCardProps) {
  return (
    <article data-testid={props["data-testid"]} className={cn("flex flex-col gap-md", className)}>
      <div className="flex flex-wrap gap-sm">
        <Badge label={KIND_LABELS[kind] ?? titleCase(kind)} tone="stable" />
        <Badge label={titleCase(cognitiveLevel)} />
        <Badge
          label={grounding === "online" ? "From online sources" : "From my notes"}
          tone={grounding === "online" ? "accent" : "neutral"}
          data-testid="grounding-badge"
        />
      </div>
      <h2 className="whitespace-pre-line font-heading text-headline-md font-semibold leading-snug text-foreground [overflow-wrap:anywhere]">
        <InlineMarkdown text={stem} />
      </h2>
      {children}
    </article>
  );
}
