import { useState } from "react";

import { Card } from "@self-study/ui/Card";
import { ContentChunk } from "@self-study/ui/ContentChunk";
import { FeedbackPanel } from "@self-study/ui/FeedbackPanel";
import { MessageList, type MessageListItem } from "@self-study/ui/MessageList";
import { OptionList } from "@self-study/ui/OptionList";
import { ProgressRail } from "@self-study/ui/ProgressRail";
import { QuestionCard } from "@self-study/ui/QuestionCard";
import { QuestionSkeleton } from "@self-study/ui/LoadingSkeletons";

const SAMPLE_LESSON = `## How a B-tree stays balanced

A **B-tree** keeps every leaf at the same depth, so lookups cost $O(\\log_b n)$ page reads.

Three rules do the work:

1. Every node holds between *b/2* and *b* keys.
2. When a node overflows, it **splits** and pushes the middle key up.
3. When it underflows, it borrows from or merges with a sibling.

> Splits propagate upwards, so the tree only grows taller when the root splits.

$$ \\text{height} \\le \\log_{b/2} \\frac{n+1}{2} $$

See [the original paper](https://example.com/btree) for the proof, or use \`EXPLAIN\` to inspect a real index.`;

const MESSAGES: MessageListItem[] = [
  { id: "u1", role: "user", content: "Why do splits push the middle key up?" },
  {
    id: "a1",
    role: "assistant",
    content:
      "Pushing the **median** keeps both halves about the same size:\n\n- the left child keeps the smaller keys\n- the right child keeps the larger keys\n- the parent gains one separator",
  },
  { id: "a2", role: "assistant", content: "", status: "streaming" },
];

const STEPS = ["Why trees?", "Node structure", "Searching", "Splitting nodes", "Merging nodes"].map((label, index) => ({
  id: String(index),
  label,
}));

export function StudyContentGallery() {
  const [option, setOption] = useState<string | null>("Splits keep leaves at one depth");

  return (
    <section className="flex flex-col gap-lg" data-testid="study-content-gallery">
      <h2 className="font-heading text-headline-md text-foreground">Study &amp; AI content</h2>
      <div className="grid grid-cols-1 gap-lg lg:grid-cols-2">
        <Card className="flex flex-col gap-md">
          <h3 className="text-label-md font-semibold uppercase tracking-wide text-text-muted">Lesson text</h3>
          <ContentChunk markdown={SAMPLE_LESSON} />
        </Card>
        <div className="flex flex-col gap-lg">
          <Card className="flex flex-col gap-md">
            <QuestionCard
              stem="Why does a B-tree split push the **median** key up?"
              kind="mcq"
              cognitiveLevel="understand"
              grounding="notes"
            >
              <OptionList
                showShortcuts
                value={option}
                onChange={setOption}
                options={[
                  "Splits keep leaves at one depth",
                  "It makes the root smaller",
                  "It avoids rewriting the parent",
                  "Keys must be sorted by insertion time",
                ]}
              />
            </QuestionCard>
          </Card>
          <FeedbackPanel
            score={0.55}
            verdict="partial"
            corrections={["The median goes **up**, not down — the parent gains a separator key."]}
            missingPoints={["Mention that both halves end up roughly half full."]}
            modelAnswer={"Pushing the median up keeps both halves balanced and **leaves at the same depth**.\n\n- Left child: smaller keys\n- Right child: larger keys"}
            onOverride={() => undefined}
          />
        </div>
      </div>
      <div className="grid grid-cols-1 gap-lg lg:grid-cols-[16rem_minmax(0,1fr)]">
        <ProgressRail steps={STEPS} currentIndex={2} />
        <Card className="flex flex-col gap-md">
          <MessageList messages={MESSAGES} />
        </Card>
      </div>
      <QuestionSkeleton label="Loading questions preview" />
    </section>
  );
}
