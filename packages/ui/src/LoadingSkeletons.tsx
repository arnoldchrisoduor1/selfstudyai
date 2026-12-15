import type { ReactNode } from "react";

import { Skeleton } from "./Skeleton";
import { cn } from "./cn";

interface SkeletonLayoutProps {
  /** Announced to screen readers while content loads. */
  label: string;
  className?: string;
}

function LoadingRegion({ label, className, children }: SkeletonLayoutProps & { children: ReactNode }) {
  return (
    <div role="status" aria-busy="true" aria-live="polite" className={cn("flex w-full flex-col gap-lg", className)}>
      <span className="sr-only">{label}</span>
      {children}
    </div>
  );
}

/** Mirrors a quiz / review question screen: progress, badges, stem, options, action. */
export function QuestionSkeleton({ label, className }: SkeletonLayoutProps) {
  return (
    <LoadingRegion label={label} className={cn("max-w-3xl", className)}>
      <div className="flex flex-col gap-sm">
        <div className="flex justify-between">
          <Skeleton className="h-5 w-32" />
          <Skeleton className="h-5 w-16" />
        </div>
        <Skeleton className="h-2 w-full rounded-full" />
      </div>
      <div className="flex gap-sm">
        <Skeleton className="h-6 w-28 rounded-full" />
        <Skeleton className="h-6 w-20 rounded-full" />
        <Skeleton className="h-6 w-28 rounded-full" />
      </div>
      <div className="flex flex-col gap-xs">
        <Skeleton className="h-8 w-full" />
        <Skeleton className="h-8 w-3/4" />
      </div>
      <div className="flex flex-col gap-sm">
        {Array.from({ length: 4 }, (_, index) => (
          <Skeleton key={index} className="h-14 w-full rounded-card" />
        ))}
      </div>
      <Skeleton className="h-11 w-40" />
    </LoadingRegion>
  );
}

/** Mirrors the tutor lesson: step rail, passage card, source preview, action row. */
export function LessonSkeleton({ label, className }: SkeletonLayoutProps) {
  return (
    <LoadingRegion label={label} className={className}>
      <div className="flex flex-col gap-xs">
        <Skeleton className="h-4 w-16" />
        <Skeleton className="h-9 w-80 max-w-full" />
        <Skeleton className="h-5 w-56" />
      </div>
      <div className="grid grid-cols-1 gap-lg xl:grid-cols-[16rem_minmax(0,1fr)]">
        <div className="hidden flex-col gap-md xl:flex">
          {Array.from({ length: 5 }, (_, index) => (
            <div key={index} className="flex items-center gap-sm">
              <Skeleton className="h-6 w-6 rounded-full" />
              <Skeleton className="h-4 flex-1" />
            </div>
          ))}
        </div>
        <div className="flex flex-col gap-md">
          <Skeleton className="h-6 w-28 rounded-full" />
          {[100, 92, 96, 70].map((width, index) => (
            <Skeleton key={index} className="h-5" style={{ width: `${width}%` }} />
          ))}
          <div className="flex gap-sm pt-sm">
            <Skeleton className="h-11 w-24" />
            <Skeleton className="h-11 w-28" />
            <Skeleton className="h-11 w-40" />
          </div>
        </div>
      </div>
    </LoadingRegion>
  );
}

/** Generic page: header, stat tiles, card grid. */
export function CardListSkeleton({ label, className }: SkeletonLayoutProps) {
  return (
    <LoadingRegion label={label} className={className}>
      <div className="flex flex-col gap-xs">
        <Skeleton className="h-9 w-72 max-w-full" />
        <Skeleton className="h-5 w-96 max-w-full" />
      </div>
      <div className="grid grid-cols-1 gap-md sm:grid-cols-3">
        {Array.from({ length: 3 }, (_, index) => (
          <Skeleton key={index} className="h-24 rounded-card" />
        ))}
      </div>
      <Skeleton className="h-64 rounded-card" />
      <div className="grid grid-cols-1 gap-md lg:grid-cols-3">
        {Array.from({ length: 3 }, (_, index) => (
          <Skeleton key={index} className="h-40 rounded-card" />
        ))}
      </div>
    </LoadingRegion>
  );
}
