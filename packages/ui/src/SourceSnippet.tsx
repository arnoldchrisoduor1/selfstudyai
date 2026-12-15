import { Button } from "./Button";
import { Card } from "./Card";
import { Skeleton } from "./Skeleton";
import { cn } from "./cn";

export interface SourceSnippetAnchor {
  source_id: string;
  source_title: string;
  topic_title: string;
  page_start: number | null;
  page_end: number | null;
  page_ref: string | null;
}

export interface SourceSnippetProps {
  anchor: SourceSnippetAnchor | null;
  anchorLoading?: boolean;
  imageUrl: string | null;
  imageLoading?: boolean;
  imageError?: boolean;
  onOpenPage?: () => void;
  onShowText?: () => void;
  className?: string;
  "data-testid"?: string;
}

function citationLine(anchor: SourceSnippetAnchor): string {
  const parts = [anchor.source_title, anchor.topic_title];
  const page =
    anchor.page_start ??
    (anchor.page_ref?.replace(/^Page\s+/i, "").trim() || null);
  if (page) {
    parts.push(`p.${page}`);
  }
  return parts.filter(Boolean).join(" · ");
}

export function SourceSnippet({
  anchor,
  anchorLoading = false,
  imageUrl,
  imageLoading = false,
  imageError = false,
  onOpenPage,
  onShowText,
  className,
  ...props
}: SourceSnippetProps) {
  if (anchorLoading) {
    return (
      <Card className={cn("flex flex-col gap-sm", className)} data-testid={props["data-testid"]}>
        <Skeleton className="h-4 w-4/5" />
        <Skeleton className="aspect-[3/4] w-full max-h-80" />
      </Card>
    );
  }

  if (!anchor) {
    return null;
  }

  const page = anchor.page_start;
  const showImage = page != null && page > 0;

  return (
    <Card
      className={cn("flex flex-col gap-sm", className)}
      data-testid={props["data-testid"] ?? "source-snippet"}
    >
      <p className="text-body-sm text-text-muted" data-testid="source-snippet-citation">
        {citationLine(anchor)}
      </p>
      {showImage ? (
        <div className="relative overflow-hidden rounded-md border border-border bg-muted">
          {imageLoading ? (
            <Skeleton className="aspect-[3/4] w-full max-h-80" data-testid="source-snippet-skeleton" />
          ) : imageError ? (
            <p className="p-md text-body-sm text-text-muted" data-testid="source-snippet-image-error">
              Page image unavailable.
            </p>
          ) : imageUrl ? (
            <img
              src={imageUrl}
              alt={`${anchor.source_title} page ${page}`}
              className="max-h-80 w-full object-contain"
              data-testid="source-snippet-image"
            />
          ) : null}
        </div>
      ) : null}
      <div className="flex flex-wrap gap-sm">
        {showImage && onOpenPage ? (
          <Button variant="secondary" onClick={onOpenPage} data-testid="source-snippet-open-page">
            Open page
          </Button>
        ) : null}
        {onShowText ? (
          <Button variant="secondary" onClick={onShowText} data-testid="source-snippet-show-text">
            Show text
          </Button>
        ) : null}
      </div>
    </Card>
  );
}