import { Skeleton } from "./Skeleton";
import { cn } from "./cn";

export interface SkeletonTextProps {
  lines?: number;
  className?: string;
  "data-testid"?: string;
}

export function SkeletonText({ lines = 3, className, ...props }: SkeletonTextProps) {
  const count = Math.max(1, lines);
  return (
    <div
      data-testid={props["data-testid"] ?? "skeleton-text"}
      className={cn("flex flex-col gap-sm", className)}
    >
      {Array.from({ length: count }, (_, index) => (
        <Skeleton
          key={index}
          className={cn("h-4", index === count - 1 && count > 1 ? "w-4/5" : "w-full")}
        />
      ))}
    </div>
  );
}