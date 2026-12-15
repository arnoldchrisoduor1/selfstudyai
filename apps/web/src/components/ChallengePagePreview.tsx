import { Modal } from "@self-study/ui/Modal";
import { SourceSnippet } from "@self-study/ui/SourceSnippet";
import { EmptyState } from "@self-study/ui/EmptyState";

import { useTopicPagePreview } from "@/hooks/useTopicPagePreview";
import type { Topic } from "@/lib/api-client";

export interface ChallengePagePreviewProps {
  topic: Topic | null;
  open: boolean;
  onClose: () => void;
}

export function ChallengePagePreview({ topic, open, onClose }: ChallengePagePreviewProps) {
  const preview = useTopicPagePreview(open ? topic : null);

  return (
    <Modal
      open={open && Boolean(topic)}
      title={topic ? `Preview · ${topic.title}` : "Preview"}
      onClose={onClose}
      className="max-h-[90vh] max-w-2xl overflow-y-auto"
      data-testid="challenge-page-preview"
    >
      {!topic ? null : preview.anchorLoading ? (
        <SourceSnippet
          anchor={null}
          anchorLoading
          imageUrl={null}
          data-testid="challenge-page-preview-loading"
        />
      ) : !preview.anchor && !preview.excerpt ? (
        <EmptyState
          title="No page for this exercise"
          message="This topic has no stored page reference yet. Re-ingest the PDF or open Practice to study from text."
        />
      ) : (
        <div className="flex flex-col gap-md">
          <SourceSnippet
            anchor={
              preview.anchor ?? {
                source_id: topic.source_id,
                source_title: "Material",
                topic_title: topic.title,
                page_start: preview.page,
                page_end: preview.page,
                page_ref: preview.page != null ? `Page ${preview.page}` : null,
              }
            }
            imageUrl={preview.imageUrl}
            imageLoading={preview.imageLoading}
            imageError={preview.imageError}
            onShowText={
              preview.excerpt ? () => preview.setShowText((value) => !value) : undefined
            }
            data-testid="challenge-page-preview-snippet"
          />
          {preview.showText && preview.excerpt ? (
            <p
              className="whitespace-pre-wrap rounded-md border border-border bg-muted/40 p-md text-body-sm text-foreground"
              data-testid="challenge-page-preview-text"
            >
              {preview.excerpt}
              {preview.excerpt.length >= 1200 ? "…" : ""}
            </p>
          ) : null}
          {!preview.page && preview.excerpt ? (
            <p className="text-body-sm text-text-muted">
              No page number on this section — showing extracted text only.
            </p>
          ) : null}
          {preview.page && (preview.imageError || (!preview.imageUrl && !preview.imageLoading)) ? (
            <p className="text-body-sm text-text-muted">
              Page image needs PDFium on the API and the original PDF on disk. Use Show text for the
              excerpt.
            </p>
          ) : null}
        </div>
      )}
    </Modal>
  );
}
