import { Skeleton } from "./Skeleton";
import { SkeletonText } from "./SkeletonText";
import { cn } from "./cn";

export interface SkeletonCardProps {
  className?: string;
  "data-testid"?: string;
}

export function SkeletonCard({ className, ...props }: SkeletonCardProps) {
  return (
    <div
      data-testid={props["data-testid"] ?? "skeleton-card"}
      className={cn("flex flex-col gap-md rounded-lg border border-border bg-surface p-md", className)}
      aria-hidden="true"
    >
      <Skeleton className="h-5 w-2/5" />
      <SkeletonText lines={2} />
      <Skeleton className="h-9 w-full max-w-xs" />
    </div>
  );
}