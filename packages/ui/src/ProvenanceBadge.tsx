import { Badge } from "./Badge";

export type Provenance = "from_source" | "supplemented";

export interface ProvenanceBadgeProps {
  provenance: Provenance;
  className?: string;
  "data-testid"?: string;
}

const copy: Record<Provenance, { label: string; tone: "neutral" | "review" }> = {
  from_source: { label: "From notes", tone: "neutral" },
  supplemented: { label: "Supplemented", tone: "review" },
};

export function ProvenanceBadge({ provenance, className, ...props }: ProvenanceBadgeProps) {
  const item = copy[provenance];
  return (
    <Badge
      label={item.label}
      tone={item.tone}
      className={className}
      data-testid={props["data-testid"] ?? `provenance-${provenance}`}
    />
  );
}
