import type { CSSProperties } from "react";

import { cn } from "./cn";

export interface SkeletonProps {
  className?: string;
  style?: CSSProperties;
  "data-testid"?: string;
}

export function Skeleton({ className, style, ...props }: SkeletonProps) {
  return (
    <div
      aria-hidden="true"
      style={style}
      data-testid={props["data-testid"]}
      className={cn("animate-pulse rounded-md bg-muted motion-reduce:animate-none", className)}
    />
  );
}
