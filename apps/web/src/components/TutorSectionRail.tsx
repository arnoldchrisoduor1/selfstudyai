import { useEffect, useRef } from "react";

import { Icon } from "@self-study/ui/Icon";
import { ProgressBar } from "@self-study/ui/ProgressBar";
import { cn } from "@self-study/ui/cn";

import type { TutorSectionState } from "@/lib/api-client";

export interface RailSection {
  index: number;
  title: string;
  state: TutorSectionState;
}

export function TutorSectionRail({
  sections,
  completed,
  className,
}: {
  sections: RailSection[];
  completed: number;
  className?: string;
}) {
  const currentRef = useRef<HTMLLIElement>(null);
  const currentIndex = sections.find((section) => section.state === "current")?.index ?? -1;
  const total = sections.length;
  const percent = total === 0 ? 0 : Math.round((completed / total) * 100);

  useEffect(() => {
    const node = currentRef.current;
    if (!node || typeof node.scrollIntoView !== "function") return;
    const reduce = window.matchMedia?.("(prefers-reduced-motion: reduce)").matches;
    node.scrollIntoView({ block: "nearest", behavior: reduce ? "auto" : "smooth" });
  }, [currentIndex]);

  return (
    <nav aria-label="Lesson sections" data-testid="tutor-section-rail" className={cn("flex min-w-0 flex-col gap-sm", className)}>
      <div className="flex flex-col gap-xs">
        <p className="text-label-md font-semibold uppercase tracking-wide text-text-muted">
          Sections · <span data-testid="tutor-progress-count">{completed}/{total}</span> done
        </p>
        <ProgressBar value={percent} />
        <p className="text-body-sm text-foreground md:hidden">
          {sections.find((section) => section.state === "current")?.title ?? "Lesson"}
        </p>
      </div>
      <ol className="sidebar-scroll hidden max-h-[calc(100vh-18rem)] min-h-24 flex-col gap-xs overflow-y-auto pr-xs md:flex">
        {sections.map((section) => (
          <li
            key={section.index}
            ref={section.state === "current" ? currentRef : undefined}
            aria-current={section.state === "current" ? "step" : undefined}
            data-state={section.state}
            data-testid="tutor-section"
            className={cn(
              "flex items-start gap-sm rounded-md border px-sm py-xs transition-colors duration-fast",
              section.state === "current" && "border-primary bg-primary-subtle",
              section.state === "done" && "border-status-strong-border bg-status-strong-bg/40",
              section.state === "upcoming" && "border-transparent",
            )}
          >
            <span
              aria-hidden="true"
              className={cn(
                "mt-0.5 inline-flex h-6 w-6 shrink-0 items-center justify-center rounded-full border-2 text-primary-foreground",
                section.state === "done" && "border-status-strong bg-status-strong",
                section.state === "current" && "border-primary bg-primary",
                section.state === "upcoming" && "border-border bg-surface text-text-muted",
              )}
            >
              {section.state === "done" ? (
                <Icon name="check" size="sm" className="!text-[0.875rem]" />
              ) : section.state === "current" ? (
                <span className="h-2 w-2 rounded-full bg-primary-foreground motion-safe:animate-pulse" />
              ) : (
                <span className="text-label-sm">{section.index + 1}</span>
              )}
            </span>
            <span
              className={cn(
                "min-w-0 pt-0.5 text-body-md leading-snug",
                section.state === "current" ? "font-semibold text-foreground" : "text-text-muted",
              )}
            >
              <span className="sr-only">
                {section.state === "current" ? "Current section. " : section.state === "done" ? "Completed. " : "Upcoming. "}
              </span>
              {section.title || `Section ${section.index + 1}`}
            </span>
          </li>
        ))}
      </ol>
    </nav>
  );
}
