import { useEffect, useState } from "react";

import { Button } from "@self-study/ui/Button";
import { Card } from "@self-study/ui/Card";
import { Checkbox } from "@self-study/ui/Checkbox";
import { FileDropzone } from "@self-study/ui/FileDropzone";
import { Input } from "@self-study/ui/Input";
import { useToast } from "@self-study/ui/useToast";

import { ApiError, importSourceUrl, listFlags, uploadSource } from "@/lib/api-client";

const UPLOAD_HINT = "PDF, EPUB, Markdown and text · size limit set by the server";

export interface MaterialUploadPanelProps {
  subjectId: string;
  onUploaded?: () => void;
  className?: string;
  "data-testid"?: string;
}

export function MaterialUploadPanel({ subjectId, onUploaded, className, "data-testid": testId }: MaterialUploadPanelProps) {
  const { push } = useToast();
  const [url, setUrl] = useState("");
  const [urlOn, setUrlOn] = useState(false);
  const [stagesOn, setStagesOn] = useState(false);
  const [generateQuestions, setGenerateQuestions] = useState(false);
  const [ocr, setOcr] = useState(false);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    let live = true;
    listFlags()
      .then((body) => {
        if (!live) return;
        setUrlOn(body.flags.url_import === true);
        setStagesOn(body.flags.ingestion_stages === true);
      })
      .catch(() => undefined);
    return () => {
      live = false;
    };
  }, []);

  async function onFile(file: File) {
    if (!subjectId) {
      push("Pick a subject first", "warning");
      return;
    }
    setBusy(true);
    try {
      await uploadSource({
        subjectId,
        file,
        generateQuestions: stagesOn ? generateQuestions : undefined,
        ocr: stagesOn ? ocr : undefined,
      });
      push("Upload started", "success");
      onUploaded?.();
    } catch (error) {
      if (error instanceof ApiError && error.status === 413) {
        push("Upload failed: the file exceeds the server's upload size limit.", "error");
      } else {
        push("Upload failed. Check your connection and try again.", "error");
      }
    } finally {
      setBusy(false);
    }
  }

  async function importUrl() {
    if (!subjectId || !url.trim()) return;
    setBusy(true);
    try {
      await importSourceUrl({ subject_id: subjectId, url: url.trim() });
      push("Import started", "success");
      setUrl("");
      onUploaded?.();
    } catch {
      push("Import failed", "error");
    } finally {
      setBusy(false);
    }
  }

  return (
    <Card
      id="subject-material-upload"
      data-testid={testId}
      className={`rounded-lg border-dashed p-lg shadow-sm ${className ?? ""}`}
    >
      <div className="flex flex-col gap-md">
        <FileDropzone
          label="Add material"
          hint={UPLOAD_HINT}
          accept={stagesOn ? ".md,.txt,.pdf,.epub,.docx,.png,.jpg,.jpeg" : ".md,.txt,.pdf,.epub"}
          onFile={(file) => void onFile(file)}
          disabled={!subjectId || busy}
          data-testid="subject-upload"
        />
        <div className="flex flex-wrap items-end gap-sm">
          <div className="min-w-0 flex-1">
            <Input
              label="Import from URL"
              value={url}
              disabled={!urlOn || busy}
              placeholder={urlOn ? "https://example.com/notes.txt" : "Coming soon"}
              onChange={(event) => setUrl(event.target.value)}
            />
          </div>
          <Button
            variant="secondary"
            disabled={!urlOn || busy}
            title={urlOn ? undefined : "Coming soon"}
            className="disabled:opacity-100"
            onClick={() => void importUrl()}
          >
            Import from URL
          </Button>
        </div>
        {stagesOn ? (
          <div className="flex flex-wrap gap-md">
            <Checkbox
              label="Generate questions"
              checked={generateQuestions}
              onChange={(event) => setGenerateQuestions(event.target.checked)}
            />
            <Checkbox label="OCR" checked={ocr} onChange={(event) => setOcr(event.target.checked)} />
          </div>
        ) : null}
      </div>
    </Card>
  );
}