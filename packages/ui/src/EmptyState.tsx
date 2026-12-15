import type { ReactNode } from "react";

import { Icon } from "./Icon";
import { cn } from "./cn";

export interface EmptyStateProps {
  title: string;
  message: string;
  icon?: string;
  action?: ReactNode;
  className?: string;
  "data-testid"?: string;
}

export function EmptyState({ title, message, icon, action, className, ...props }: EmptyStateProps) {
  return (
    <div
      data-testid={props["data-testid"] ?? "empty-state"}
      className={cn(
        "rounded-lg border border-border bg-card p-lg text-card-foreground shadow-sm",
        className,
      )}
    >
      {icon ? (
        <Icon name={icon} size="lg" className="mb-sm text-text-muted" />
      ) : null}
      <h2 className="font-heading text-headline-sm text-foreground">{title}</h2>
      <p className="mt-sm text-body-md text-text-muted">{message}</p>
      {action ? <div className="mt-md">{action}</div> : null}
    </div>
  );
}