import { useEffect, useState } from "react";

import {
  ApiError,
  fetchSourcePageObjectUrl,
  getChunkAnchor,
  type ChunkAnchor,
} from "@/lib/api-client";

export function useChunkSourceSnippet(chunkId: string | null | undefined) {
  const [anchor, setAnchor] = useState<ChunkAnchor | null>(null);
  const [anchorLoading, setAnchorLoading] = useState(false);
  const [imageUrl, setImageUrl] = useState<string | null>(null);
  const [imageLoading, setImageLoading] = useState(false);
  const [imageError, setImageError] = useState(false);

  useEffect(() => {
    if (!chunkId) {
      setAnchor(null);
      return;
    }
    let live = true;
    setAnchorLoading(true);
    getChunkAnchor(chunkId)
      .then((row) => {
        if (live) setAnchor(row);
      })
      .catch((err: unknown) => {
        if (!live) return;
        if (err instanceof ApiError && err.status === 404) {
          setAnchor(null);
          return;
        }
        setAnchor(null);
      })
      .finally(() => {
        if (live) setAnchorLoading(false);
      });
    return () => {
      live = false;
    };
  }, [chunkId]);

  const page = anchor?.page_start ?? null;
  const sourceId = anchor?.source_id ?? null;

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

  return { anchor, anchorLoading, imageUrl, imageLoading, imageError, page, sourceId };
}