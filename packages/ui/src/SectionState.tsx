import type { ReactNode } from "react";

import { EmptyState, type EmptyStateProps } from "./EmptyState";
import { ErrorState, type ErrorStateProps } from "./ErrorState";
import { SkeletonCard } from "./SkeletonCard";
import { cn } from "./cn";

export type SectionStatus = "loading" | "empty" | "error" | "ready" | "refreshing";

export interface SectionStateProps {
  status: SectionStatus;
  children?: ReactNode;
  loading?: ReactNode;
  empty?: Pick<EmptyStateProps, "title" | "message" | "icon" | "action">;
  error?: Pick<ErrorStateProps, "title" | "message">;
  onRetry?: () => void;
  className?: string;
  "data-testid"?: string;
}

function DefaultLoading() {
  return (
    <div className="flex flex-col gap-md" data-testid="section-state-loading">
      <SkeletonCard />
    </div>
  );
}

export function SectionState({
  status,
  children,
  loading,
  empty,
  error,
  onRetry,
  className,
  ...props
}: SectionStateProps) {
  if (status === "loading") {
    return <div className={className}>{loading ?? <DefaultLoading />}</div>;
  }

  if (status === "empty" && empty) {
    return (
      <div className={className} data-testid={props["data-testid"]}>
        <EmptyState {...empty} data-testid={props["data-testid"] ? `${props["data-testid"]}-empty` : undefined} />
      </div>
    );
  }

  if (status === "error" && error) {
    return (
      <div className={className} data-testid={props["data-testid"]}>
        <ErrorState
          {...error}
          onRetry={onRetry}
          data-testid={props["data-testid"] ? `${props["data-testid"]}-error` : undefined}
        />
      </div>
    );
  }

  if (status === "refreshing") {
    return (
      <div className={cn("relative", className)} data-testid={props["data-testid"] ?? "section-state-refreshing"}>
        <div
          className="pointer-events-none absolute inset-x-0 top-0 z-10 h-1 overflow-hidden bg-muted"
          aria-hidden="true"
        >
          <div className="h-full w-1/3 animate-pulse bg-primary motion-reduce:animate-none motion-reduce:opacity-70" />
        </div>
        <div className="opacity-90 motion-reduce:opacity-100">{children}</div>
      </div>
    );
  }

  return (
    <div className={className} data-testid={props["data-testid"]}>
      {children}
    </div>
  );
}