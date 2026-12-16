import { useMemo, useState } from "react";

import { Badge } from "@self-study/ui/Badge";
import { Button } from "@self-study/ui/Button";
import { Checkbox } from "@self-study/ui/Checkbox";
import { Icon } from "@self-study/ui/Icon";
import { Input } from "@self-study/ui/Input";
import { cn } from "@self-study/ui/cn";

import type { Topic } from "@/lib/api-client";

export interface TutorTopicMastery {
  card_count: number;
  mastery_pct: number;
  status: string;
}

export interface TutorTopicProgress {
  step: number;
  total: number;
}

export interface TutorTopicPickerProps {
  topics: Topic[];
  selectedIds: string[];
  onSelectedIdsChange: (ids: string[]) => void;
  masteryByTopicId?: Map<string, TutorTopicMastery>;
  progressByTopicId?: Map<string, TutorTopicProgress>;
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

function collectIds(node: TopicNode): string[] {
  const ids = [node.topic.id];
  for (const child of node.children) ids.push(...collectIds(child));
  return ids;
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
  selected,
  onToggle,
  onToggleBranch,
  expanded,
  onExpandToggle,
  masteryByTopicId,
  progressByTopicId,
}: {
  node: TopicNode;
  depth: number;
  query: string;
  selected: Set<string>;
  onToggle: (topicId: string, checked: boolean) => void;
  onToggleBranch: (ids: string[], checked: boolean) => void;
  expanded: Set<string>;
  onExpandToggle: (id: string) => void;
  masteryByTopicId?: Map<string, TutorTopicMastery>;
  progressByTopicId?: Map<string, TutorTopicProgress>;
}) {
  if (!matchesSearch(node, query)) return null;
  const hasChildren = node.children.length > 0;
  const open = expanded.has(node.topic.id) || Boolean(query);
  const branchIds = collectIds(node);
  const branchSelected = branchIds.filter((id) => selected.has(id));
  const branchChecked = branchSelected.length === branchIds.length;
  const branchIndeterminate = branchSelected.length > 0 && !branchChecked;
  const mastery = masteryByTopicId?.get(node.topic.id);
  const progress = progressByTopicId?.get(node.topic.id);
  const checked = hasChildren ? branchChecked : selected.has(node.topic.id);

  return (
    <div className="flex flex-col gap-xs">
      <div
        className="flex min-h-11 items-center gap-xs rounded-md pr-xs hover:bg-muted/50"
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
        <div className="flex min-w-0 flex-1 items-center gap-sm">
          <Checkbox
            label={node.topic.title}
            checked={checked}
            ref={(el) => {
              if (el) el.indeterminate = hasChildren && branchIndeterminate;
            }}
            data-testid="tutor-topic"
            onChange={(event) =>
              hasChildren
                ? onToggleBranch(branchIds, event.target.checked)
                : onToggle(node.topic.id, event.target.checked)
            }
            className="min-w-0 flex-1"
          />
          <div className="flex shrink-0 items-center gap-xs">
            {progress && progress.total > 0 ? (
              <span
                className="font-mono text-label-sm text-text-subtle"
                title="Lesson progress"
              >
                {progress.step}/{progress.total}
              </span>
            ) : null}
            {mastery && mastery.card_count > 0 ? (
              <Badge
                label={`${Math.round(mastery.mastery_pct)}%`}
                tone={
                  mastery.status === "Strong"
                    ? "strong"
                    : mastery.status === "Review"
                      ? "review"
                      : mastery.status === "Weak"
                        ? "weak"
                        : "stable"
                }
              />
            ) : null}
          </div>
        </div>
      </div>
      {hasChildren && open
        ? node.children.map((child) => (
            <TreeRow
              key={child.topic.id}
              node={child}
              depth={depth + 1}
              query={query}
              selected={selected}
              onToggle={onToggle}
              onToggleBranch={onToggleBranch}
              expanded={expanded}
              onExpandToggle={onExpandToggle}
              masteryByTopicId={masteryByTopicId}
              progressByTopicId={progressByTopicId}
            />
          ))
        : null}
    </div>
  );
}

export function TutorTopicPicker({
  topics,
  selectedIds,
  onSelectedIdsChange,
  masteryByTopicId,
  progressByTopicId,
  className,
  ...props
}: TutorTopicPickerProps) {
  const [search, setSearch] = useState("");
  const [expanded, setExpanded] = useState<Set<string>>(() => new Set());
  const lessonTopics = useMemo(() => topics.filter(isTutorLessonTopic), [topics]);
  const forest = useMemo(() => buildForest(lessonTopics), [lessonTopics]);
  const selected = useMemo(() => new Set(selectedIds), [selectedIds]);
  const query = search.trim().toLowerCase();

  function onToggle(topicId: string, checked: boolean) {
    const next = new Set(selected);
    if (checked) next.add(topicId);
    else next.delete(topicId);
    onSelectedIdsChange([...next]);
  }

  function onToggleBranch(ids: string[], checked: boolean) {
    const next = new Set(selected);
    for (const id of ids) {
      if (checked) next.add(id);
      else next.delete(id);
    }
    onSelectedIdsChange([...next]);
  }

  function onExpandToggle(id: string) {
    setExpanded((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  }

  return (
    <div
      className={cn("flex flex-col gap-sm", className)}
      data-testid={props["data-testid"] ?? "tutor-topic-picker"}
    >
      <Input
        label="Search topics"
        value={search}
        onChange={(event) => setSearch(event.target.value)}
        placeholder="Find a chapter or section"
        data-testid="tutor-topic-search"
      />
      <div className="flex flex-wrap items-center justify-between gap-xs">
        <p className="text-label-sm text-text-muted">
          {selectedIds.length
            ? `${selectedIds.length} topic${selectedIds.length === 1 ? "" : "s"} selected`
            : "Select a chapter or any sections inside it"}
        </p>
        <div className="flex flex-wrap gap-xs">
          <Button
            type="button"
            variant="quiet"
            size="sm"
            onClick={() => onSelectedIdsChange(lessonTopics.map((topic) => topic.id))}
          >
            Select all
          </Button>
          <Button type="button" variant="quiet" size="sm" onClick={() => onSelectedIdsChange([])}>
            Clear
          </Button>
        </div>
      </div>
      <div className="max-h-72 overflow-y-auto rounded-md border border-border bg-surface p-sm">
        {forest.length === 0 ? (
          <p className="p-sm text-body-sm text-text-muted">No study topics for this subject.</p>
        ) : (
          forest.map((node) => (
            <TreeRow
              key={node.topic.id}
              node={node}
              depth={0}
              query={query}
              selected={selected}
              onToggle={onToggle}
              onToggleBranch={onToggleBranch}
              expanded={expanded}
              onExpandToggle={onExpandToggle}
              masteryByTopicId={masteryByTopicId}
              progressByTopicId={progressByTopicId}
            />
          ))
        )}
      </div>
    </div>
  );
}
