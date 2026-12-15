import { useEffect, useState } from "react";

import {
  ApiError,
  fetchSourcePageObjectUrl,
  getChunkAnchor,
  listChunks,
  type Chunk,
  type ChunkAnchor,
  type Topic,
} from "@/lib/api-client";

function pageFromRef(pageRef: string | null | undefined): number | null {
  if (!pageRef) return null;
  const match = pageRef.trim().match(/(?:page\s*)?(\d+)/i);
  if (!match) return null;
  const n = Number(match[1]);
  return Number.isFinite(n) && n > 0 ? n : null;
}

function pickPreviewChunk(chunks: Chunk[]): Chunk | null {
  const withPage = chunks.find((chunk) => pageFromRef(chunk.page_ref) != null);
  return withPage ?? chunks[0] ?? null;
}

export function useTopicPagePreview(topic: Topic | null) {
  const [anchor, setAnchor] = useState<ChunkAnchor | null>(null);
  const [excerpt, setExcerpt] = useState<string | null>(null);
  const [anchorLoading, setAnchorLoading] = useState(false);
  const [imageUrl, setImageUrl] = useState<string | null>(null);
  const [imageLoading, setImageLoading] = useState(false);
  const [imageError, setImageError] = useState(false);
  const [showText, setShowText] = useState(false);

  useEffect(() => {
    setShowText(false);
    if (!topic) {
      setAnchor(null);
      setExcerpt(null);
      return;
    }
    let live = true;
    setAnchorLoading(true);
    listChunks(topic.source_id, topic.id)
      .then(async (chunks) => {
        const chunk = pickPreviewChunk(chunks);
        if (!chunk) {
          if (live) {
            setAnchor(null);
            setExcerpt(null);
          }
          return;
        }
        if (live) setExcerpt(chunk.text.slice(0, 1200));
        try {
          const row = await getChunkAnchor(chunk.id);
          if (live) setAnchor(row);
        } catch (err: unknown) {
          if (!live) return;
          if (err instanceof ApiError && err.status === 404) {
            setAnchor({
              source_id: topic.source_id,
              source_title: "Material",
              topic_title: topic.title,
              page_start: pageFromRef(chunk.page_ref),
              page_end: pageFromRef(chunk.page_ref),
              page_ref: chunk.page_ref,
            });
            return;
          }
          setAnchor(null);
        }
      })
      .catch(() => {
        if (live) {
          setAnchor(null);
          setExcerpt(null);
        }
      })
      .finally(() => {
        if (live) setAnchorLoading(false);
      });
    return () => {
      live = false;
    };
  }, [topic]);

  const page = anchor?.page_start ?? null;
  const sourceId = anchor?.source_id ?? topic?.source_id ?? null;

  useEffect(() => {
    if (!sourceId || !page) {
      setImageUrl(null);
      setImageError(false);
      return;
    }
    let live = true;
    let objectUrl: string | null = null;
    setImageLoading(true);
    setImageError(false);
    fetchSourcePageObjectUrl(sourceId, page)
      .then((url) => {
        if (!live) {
          URL.revokeObjectURL(url);
          return;
        }
        objectUrl = url;
        setImageUrl(url);
      })
      .catch(() => {
        if (live) setImageError(true);
      })
      .finally(() => {
        if (live) setImageLoading(false);
      });
    return () => {
      live = false;
      if (objectUrl) URL.revokeObjectURL(objectUrl);
    };
  }, [sourceId, page]);

  return {
    anchor,
    anchorLoading,
    imageUrl,
    imageLoading,
    imageError,
    excerpt,
    showText,
    setShowText,
    page,
  };
}
