import { useCallback, useEffect, useState } from "react";

import { Button } from "@self-study/ui/Button";
import { Card } from "@self-study/ui/Card";
import { Icon } from "@self-study/ui/Icon";

import { fetchSourcePageObjectUrl, type TutorPageRef } from "@/lib/api-client";

function usePageImage(sourceId: string | null, page: number | null) {
  const [state, setState] = useState<{ url: string | null; loading: boolean; error: boolean }>({
    url: null,
    loading: false,
    error: false,
  });

  useEffect(() => {
    if (!sourceId || !page || page < 1) {
      setState({ url: null, loading: false, error: false });
      return;
    }
    let live = true;
    let objectUrl: string | null = null;
    setState({ url: null, loading: true, error: false });
    fetchSourcePageObjectUrl(sourceId, page)
      .then((url) => {
        if (!live) {
          URL.revokeObjectURL(url);
          return;
        }
        objectUrl = url;
        setState({ url, loading: false, error: false });
      })
      .catch(() => {
        if (live) setState({ url: null, loading: false, error: true });
      });
    return () => {
      live = false;
      if (objectUrl) URL.revokeObjectURL(objectUrl);
    };
  }, [sourceId, page]);

  return state;
}

const MIN_ZOOM = 0.5;
const MAX_ZOOM = 4;

function PageViewer({
  sourceId,
  page,
  onPage,
  onClose,
}: {
  sourceId: string;
  page: number;
  onPage: (page: number) => void;
  onClose: () => void;
}) {
  const [zoom, setZoom] = useState(1);
  const image = usePageImage(sourceId, page);

  useEffect(() => {
    function onKey(event: KeyboardEvent) {
      if (event.key === "Escape") onClose();
      else if (event.key === "ArrowLeft") onPage(Math.max(1, page - 1));
      else if (event.key === "ArrowRight") onPage(page + 1);
      else if (event.key === "+" || event.key === "=") setZoom((z) => Math.min(MAX_ZOOM, z + 0.25));
      else if (event.key === "-") setZoom((z) => Math.max(MIN_ZOOM, z - 0.25));
      else if (event.key === "0") setZoom(1);
    }
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [page, onPage, onClose]);

  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-label={`Page ${page}`}
      data-testid="tutor-page-viewer"
      className="fixed inset-0 z-modal flex flex-col bg-foreground/80 p-md"
    >
      <div className="mb-sm flex flex-wrap items-center justify-between gap-sm rounded-md bg-card px-md py-xs">
        <span className="text-body-md font-semibold text-foreground">Page {page}</span>
        <div className="flex flex-wrap items-center gap-xs">
          <Button variant="secondary" size="sm" aria-label="Previous page" disabled={page <= 1} onClick={() => onPage(page - 1)}>
            <Icon name="chevron_left" size="sm" />
          </Button>
          <Button variant="secondary" size="sm" aria-label="Next page" onClick={() => onPage(page + 1)}>
            <Icon name="chevron_right" size="sm" />
          </Button>
          <Button variant="secondary" size="sm" aria-label="Zoom out" onClick={() => setZoom((z) => Math.max(MIN_ZOOM, z - 0.25))}>
            <Icon name="zoom_out" size="sm" />
          </Button>
          <span className="w-12 text-center text-body-sm text-text-muted" data-testid="tutor-page-zoom">
            {Math.round(zoom * 100)}%
          </span>
          <Button variant="secondary" size="sm" aria-label="Zoom in" onClick={() => setZoom((z) => Math.min(MAX_ZOOM, z + 0.25))}>
            <Icon name="zoom_in" size="sm" />
          </Button>
          <Button variant="secondary" size="sm" onClick={onClose} aria-label="Close viewer">
            <Icon name="close" size="sm" />
            Close
          </Button>
        </div>
      </div>
      <div className="flex min-h-0 flex-1 justify-center overflow-auto rounded-md bg-surface-dim p-sm">
        {image.loading ? (
          <p role="status" className="self-center text-body-md text-text-muted">Loading page…</p>
        ) : image.url ? (
          // eslint-disable-next-line @next/next/no-img-element
          <img
            src={image.url}
            alt={`Source page ${page}`}
            className="h-auto max-w-none self-start"
            style={{ width: `${zoom * 100}%`, maxWidth: zoom <= 1 ? "100%" : "none" }}
          />
        ) : (
          <p className="self-center text-body-md text-text-muted">No page image available for page {page}.</p>
        )}
      </div>
    </div>
  );
}

export function TutorSourcePages({
  pages,
  excerpt,
  resetKey,
}: {
  pages: TutorPageRef[];
  excerpt: string;
  resetKey: string;
}) {
  const first = pages[0] ?? null;
  const [sourceId, setSourceId] = useState<string | null>(first?.source_id ?? null);
  const [page, setPage] = useState<number | null>(first?.page ?? null);
  const [viewer, setViewer] = useState(false);

  // Re-anchor on the new section; manual prev/next may have wandered past it.
  useEffect(() => {
    setSourceId(first?.source_id ?? null);
    setPage(first?.page ?? null);
    setViewer(false);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [resetKey]);

  const image = usePageImage(sourceId, page);
  const closeViewer = useCallback(() => setViewer(false), []);
  const inSection = pages.some((row) => row.source_id === sourceId && row.page === page);

  if (!first || !sourceId || !page) {
    return (
      <Card className="flex flex-col gap-sm" data-testid="tutor-source-text">
        <h2 className="text-label-md font-semibold uppercase tracking-wide text-text-muted">Source text</h2>
        <p className="text-body-sm text-text-muted">No page images for this section. Here is the source excerpt.</p>
        <p className="max-h-64 overflow-y-auto whitespace-pre-wrap rounded-md bg-muted/40 p-sm text-body-sm text-foreground">
          {excerpt.length > 1500 ? `${excerpt.slice(0, 1500)}…` : excerpt}
        </p>
      </Card>
    );
  }

  return (
    <Card className="flex flex-col gap-sm" data-testid="tutor-source-pages">
      <div className="flex items-center justify-between gap-sm">
        <h2 className="text-label-md font-semibold uppercase tracking-wide text-text-muted">Source pages</h2>
        <span className="text-body-sm text-text-muted" data-testid="tutor-page-label">
          Page {page}
          {inSection ? "" : " · outside this section"}
        </span>
      </div>
      <button
        type="button"
        data-testid="tutor-page-thumb"
        aria-label={`Open page ${page} full screen`}
        onClick={() => setViewer(true)}
        className="group relative flex min-h-40 cursor-zoom-in items-center justify-center overflow-hidden rounded-md border border-border bg-surface-dim focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
      >
        {image.loading ? (
          <span className="text-body-sm text-text-muted">Loading page…</span>
        ) : image.url ? (
          // eslint-disable-next-line @next/next/no-img-element
          <img src={image.url} alt={`Source page ${page}`} className="max-h-72 w-full object-contain" />
        ) : (
          <span className="px-sm text-center text-body-sm text-text-muted">No image for this page.</span>
        )}
        <span className="absolute bottom-xs right-xs inline-flex items-center gap-xs rounded-full bg-foreground/70 px-sm py-0.5 text-label-sm text-background opacity-0 transition-opacity group-hover:opacity-100 group-focus-visible:opacity-100">
          <Icon name="open_in_full" size="sm" /> Expand
        </span>
      </button>
      <div className="flex items-center justify-between gap-xs">
        <Button variant="secondary" size="sm" disabled={page <= 1} data-testid="tutor-page-prev" onClick={() => setPage(Math.max(1, page - 1))}>
          <Icon name="chevron_left" size="sm" /> Prev
        </Button>
        <Button variant="secondary" size="sm" data-testid="tutor-page-next" onClick={() => setPage(page + 1)}>
          Next <Icon name="chevron_right" size="sm" />
        </Button>
      </div>
      {pages.length > 1 ? (
        <div className="flex flex-wrap gap-xs" aria-label="Pages in this section">
          {pages.map((row) => (
            <button
              key={`${row.source_id}-${row.page}`}
              type="button"
              onClick={() => {
                setSourceId(row.source_id);
                setPage(row.page);
              }}
              className={`rounded-full border px-sm py-0.5 text-label-sm ${
                row.source_id === sourceId && row.page === page
                  ? "border-primary bg-primary-subtle text-foreground"
                  : "border-border text-text-muted hover:bg-muted"
              }`}
            >
              {row.label || `p. ${row.page}`}
            </button>
          ))}
        </div>
      ) : null}
      {viewer ? <PageViewer sourceId={sourceId} page={page} onPage={setPage} onClose={closeViewer} /> : null}
    </Card>
  );
}
