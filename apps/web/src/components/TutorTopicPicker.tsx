import { useEffect, useMemo, useRef, useState } from "react";

import { Button } from "@self-study/ui/Button";
import { Icon } from "@self-study/ui/Icon";
import { Input } from "@self-study/ui/Input";
import { cn } from "@self-study/ui/cn";

import type { Topic } from "@/lib/api-client";

export interface TutorTopicPickerProps {
  topics: Topic[];
  value: string;
  onChange: (topicId: string) => void;
  className?: string;
  "data-testid"?: string;
}

interface TopicNode {
  topic: Topic;
  children: TopicNode[];
}

/** Lesson topics only — hide front/back matter and book exercises (those go to Challenges). */
export function isTutorLessonTopic(topic: Topic): boolean {
  const role = (topic.role ?? "core").toLowerCase();
  if (role === "front" || role === "back" || role === "solutions" || role === "exercises") {
    return false;
  }
  if (topic.include_in_study === false) return false;
  return true;
}

export function isExerciseTopic(topic: Topic): boolean {
  const role = (topic.role ?? "").toLowerCase();
  if (role === "exercises") return true;
  const title = topic.title.trim().toLowerCase();
  return (
    title === "exercise" ||
    title === "exercises" ||
    title === "problems" ||
    title === "questions" ||
    title.endsWith(" exercises") ||
    title.endsWith(" problems") ||
    title.includes("end-of-chapter exercise")
  );
}

function buildForest(rows: Topic[]): TopicNode[] {
  const nodes = new Map<string, TopicNode>();
  for (const topic of rows) {
    nodes.set(topic.id, { topic, children: [] });
  }
  const roots: TopicNode[] = [];
  for (const node of nodes.values()) {
    const parentId = node.topic.parent_id;
    const parent = parentId ? nodes.get(parentId) : undefined;
    if (parent) parent.children.push(node);
    else roots.push(node);
  }
  const sortNodes = (list: TopicNode[]) => {
    list.sort(
      (a, b) => a.topic.position - b.topic.position || a.topic.title.localeCompare(b.topic.title),
    );
    list.forEach((row) => sortNodes(row.children));
  };
  sortNodes(roots);
  return roots;
}

function matchesSearch(node: TopicNode, query: string): boolean {
  if (!query) return true;
  if (node.topic.title.toLowerCase().includes(query)) return true;
  return node.children.some((child) => matchesSearch(child, query));
}

function TreeRow({
  node,
  depth,
  query,
  selectedId,
  onSelect,
  expanded,
  onExpandToggle,
}: {
  node: TopicNode;
  depth: number;
  query: string;
  selectedId: string;
  onSelect: (id: string) => void;
  expanded: Set<string>;
  onExpandToggle: (id: string) => void;
}) {
  if (!matchesSearch(node, query)) return null;
  const hasChildren = node.children.length > 0;
  const open = expanded.has(node.topic.id) || Boolean(query);
  const selected = node.topic.id === selectedId;

  return (
    <div className="flex flex-col gap-xs">
      <div
        className={cn(
          "flex min-h-11 items-center gap-xs rounded-md pr-xs",
          selected ? "bg-primary-subtle" : "hover:bg-muted/50",
        )}
        style={{ paddingLeft: `${depth * 12 + 4}px` }}
      >
        {hasChildren ? (
          <Button
            type="button"
            variant="quiet"
            size="sm"
            className="h-9 w-9 shrink-0 p-0"
            aria-expanded={open}
            aria-label={open ? "Collapse section" : "Expand section"}
            onClick={() => onExpandToggle(node.topic.id)}
          >
            <Icon name={open ? "expand_more" : "chevron_right"} size="sm" />
          </Button>
        ) : (
          <span className="inline-block h-9 w-9 shrink-0" aria-hidden />
        )}
        <Button
          type="button"
          variant="quiet"
          data-testid="tutor-topic"
          className={cn(
            "h-auto min-h-11 min-w-0 flex-1 justify-start whitespace-normal py-sm text-left font-normal",
            selected ? "text-primary" : "text-foreground",
          )}
          aria-pressed={selected}
          onClick={() => onSelect(node.topic.id)}
        >
          {node.topic.title}
        </Button>
      </div>
      {hasChildren && open
        ? node.children.map((child) => (
            <TreeRow
              key={child.topic.id}
              node={child}
              depth={depth + 1}
              query={query}
              selectedId={selectedId}
              onSelect={onSelect}
              expanded={expanded}
              onExpandToggle={onExpandToggle}
            />
          ))
        : null}
    </div>
  );
}

export function TutorTopicPicker({
  topics,
  value,
  onChange,
  className,
  ...props
}: TutorTopicPickerProps) {
  const [open, setOpen] = useState(false);
  const [search, setSearch] = useState("");
  const [expanded, setExpanded] = useState<Set<string>>(() => new Set());
  const rootRef = useRef<HTMLDivElement>(null);

  const lessonTopics = useMemo(() => topics.filter(isTutorLessonTopic), [topics]);
  const forest = useMemo(() => buildForest(lessonTopics), [lessonTopics]);
  const selected = lessonTopics.find((topic) => topic.id === value);
  const query = search.trim().toLowerCase();

  useEffect(() => {
    if (!open) return;
    function onDoc(event: MouseEvent) {
      if (!rootRef.current?.contains(event.target as Node)) setOpen(false);
    }
    function onKey(event: KeyboardEvent) {
      if (event.key === "Escape") setOpen(false);
    }
    document.addEventListener("mousedown", onDoc);
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("mousedown", onDoc);
      document.removeEventListener("keydown", onKey);
    };
  }, [open]);

  function onExpandToggle(id: string) {
    setExpanded((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  }

  function onSelect(id: string) {
    onChange(id);
    setOpen(false);
    setSearch("");
  }

  return (
    <div
      ref={rootRef}
      className={cn("relative flex flex-col gap-xs", className)}
      data-testid={props["data-testid"] ?? "tutor-topic-picker"}
    >
      <p className="text-label-md text-text-muted">Topic</p>
      <Button
        type="button"
        variant="secondary"
        className="h-auto min-h-11 w-full justify-between gap-sm py-sm text-left"
        aria-expanded={open}
        aria-haspopup="listbox"
        data-testid="tutor-topic-trigger"
        onClick={() => setOpen((current) => !current)}
      >
        <span className="min-w-0 flex-1 truncate font-medium">
          {selected?.title ?? "Choose a topic"}
        </span>
        <Icon name={open ? "expand_less" : "expand_more"} size="sm" />
      </Button>

      {open ? (
        <div
          className="absolute left-0 right-0 top-full z-20 mt-xs flex flex-col gap-sm rounded-lg border border-border bg-surface p-sm shadow-md"
          role="listbox"
          aria-label="Topics"
        >
          <Input
            label="Search topics"
            value={search}
            onChange={(event) => setSearch(event.target.value)}
            placeholder="Find a chapter or section"
            data-testid="tutor-topic-search"
          />
          <div className="max-h-72 overflow-y-auto">
            {forest.length === 0 ? (
              <p className="p-sm text-body-sm text-text-muted">No study topics for this subject.</p>
            ) : (
              forest.map((node) => (
                <TreeRow
                  key={node.topic.id}
                  node={node}
                  depth={0}
                  query={query}
                  selectedId={value}
                  onSelect={onSelect}
                  expanded={expanded}
                  onExpandToggle={onExpandToggle}
                />
              ))
            )}
          </div>
        </div>
      ) : null}
    </div>
  );
}
