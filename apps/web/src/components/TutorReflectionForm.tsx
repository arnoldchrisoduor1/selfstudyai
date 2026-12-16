import { useState } from "react";

import { Button } from "@self-study/ui/Button";
import { Card } from "@self-study/ui/Card";
import { Icon } from "@self-study/ui/Icon";
import { Textarea } from "@self-study/ui/Textarea";

import { saveTutorJournal } from "@/lib/api-client";

export function TutorReflectionForm({ sessionId, onDone }: { sessionId: string; onDone?: () => void }) {
  const [felt, setFelt] = useState("");
  const [improve, setImprove] = useState("");
  const [direction, setDirection] = useState("");
  const [state, setState] = useState<"idle" | "saving" | "saved" | "skipped" | "error">("idle");
  const empty = !felt.trim() && !improve.trim() && !direction.trim();

  if (state === "saved" || state === "skipped") {
    return (
      <Card data-testid="tutor-reflection-done" className="flex items-center gap-sm">
        <Icon name={state === "saved" ? "check_circle" : "skip_next"} className="text-status-strong" />
        <p className="text-body-md text-foreground">
          {state === "saved" ? "Reflection saved to your journal." : "Reflection skipped."}
        </p>
      </Card>
    );
  }

  async function save() {
    setState("saving");
    try {
      await saveTutorJournal(sessionId, { felt: felt.trim(), improve: improve.trim(), direction: direction.trim() });
      setState("saved");
      onDone?.();
    } catch {
      setState("error");
    }
  }

  return (
    <Card data-testid="tutor-reflection" className="flex flex-col gap-md">
      <div>
        <h2 className="font-heading text-headline-sm text-foreground">Reflect on this lesson</h2>
        <p className="text-body-md text-text-muted">A minute of reflection helps it stick. Optional — skip any time.</p>
      </div>
      <Textarea
        label="How did this lesson feel?"
        value={felt}
        data-testid="tutor-reflection-felt"
        onChange={(event) => setFelt(event.target.value)}
      />
      <Textarea
        label="What could be improved?"
        value={improve}
        data-testid="tutor-reflection-improve"
        onChange={(event) => setImprove(event.target.value)}
      />
      <Textarea
        label="Where should we go next?"
        value={direction}
        data-testid="tutor-reflection-direction"
        onChange={(event) => setDirection(event.target.value)}
      />
      {state === "error" ? (
        <p role="alert" className="text-body-sm text-status-weak">
          Could not save your reflection. Try again.
        </p>
      ) : null}
      <div className="flex flex-wrap justify-end gap-sm">
        <Button
          variant="quiet"
          data-testid="tutor-reflection-skip"
          onClick={() => {
            setState("skipped");
            onDone?.();
          }}
        >
          Skip
        </Button>
        <Button data-testid="tutor-reflection-save" disabled={empty || state === "saving"} onClick={() => void save()}>
          {state === "saving" ? "Saving…" : "Save reflection"}
        </Button>
      </div>
    </Card>
  );
}
