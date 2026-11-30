import type { ReactNode } from "react";

import { cn } from "./cn";

export interface ActionBarProps {
  children: ReactNode;
  label?: string;
  className?: string;
  "data-testid"?: string;
}

export function ActionBar({ children, label = "Actions", className, ...props }: ActionBarProps) {
  return (
    <div
      role="group"
      aria-label={label}
      data-testid={props["data-testid"] ?? "action-bar"}
      className={cn("flex flex-wrap items-center gap-sm", className)}
    >
      {children}
    </div>
  );
}
