import { useMemo, useState } from "react";

import { Badge } from "@self-study/ui/Badge";
import { Button } from "@self-study/ui/Button";
import { Checkbox } from "@self-study/ui/Checkbox";
import { Icon } from "@self-study/ui/Icon";
import { Input } from "@self-study/ui/Input";
import { cn } from "@self-study/ui/cn";

import type { Topic } from "@/lib/api-client";

export interface TopicMasteryChip {
  card_count: number;
  mastery_pct: number;
  status: string;
}

export interface QuizTopicScopePickerProps {
  topics: Topic[];
  selectedIds: string[];
  onSelectedIdsChange: (ids: string[]) => void;
  masteryByTopicId?: Map<string, TopicMasteryChip>;
  bankCountByTopicId?: Map<string, number>;
  className?: string;
  "data-testid"?: string;
}

interface TopicNode {
  topic: Topic;
  children: TopicNode[];
}

function isStudyable(topic: Topic): boolean {
  if (typeof topic.include_in_study === "boolean") return topic.include_in_study;
  return true;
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

function collectDescendantIds(node: TopicNode): string[] {
  const ids = isStudyable(node.topic) ? [node.topic.id] : [];
  for (const child of node.children) ids.push(...collectDescendantIds(child));
  return ids;
}

function matchesSearch(node: TopicNode, query: string): boolean {
  if (!query) return true;
  const hay = node.topic.title.toLowerCase();
  if (hay.includes(query)) return true;
  return node.children.some((child) => matchesSearch(child, query));
}

interface TreeRowProps {
  node: TopicNode;
  depth: number;
  query: string;
  selected: Set<string>;
  onToggle: (topicId: string, checked: boolean) => void;
  onToggleBranch: (ids: string[], checked: boolean) => void;
  expanded: Set<string>;
  onExpandToggle: (id: string) => void;
  masteryByTopicId?: Map<string, TopicMasteryChip>;
  bankCountByTopicId?: Map<string, number>;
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
  bankCountByTopicId,
}: TreeRowProps) {
  if (!matchesSearch(node, query)) return null;
  const hasChildren = node.children.length > 0;
  const open = expanded.has(node.topic.id) || Boolean(query);
  const studyable = isStudyable(node.topic);
  const branchIds = collectDescendantIds(node);
  const branchSelected = branchIds.filter((id) => selected.has(id));
  const branchChecked = branchIds.length > 0 && branchSelected.length === branchIds.length;
  const branchIndeterminate =
    branchSelected.length > 0 && branchSelected.length < branchIds.length;
  const mastery = masteryByTopicId?.get(node.topic.id);
  const bank = bankCountByTopicId?.get(node.topic.id) ?? 0;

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
          {studyable ? (
            <Checkbox
              label={node.topic.title}
              checked={selected.has(node.topic.id)}
              onChange={(event) => onToggle(node.topic.id, event.target.checked)}
              className="min-w-0 flex-1 [&_span]:truncate"
            />
          ) : hasChildren ? (
            <Checkbox
              label={node.topic.title}
              checked={branchChecked}
              ref={(el) => {
                if (el) el.indeterminate = branchIndeterminate;
              }}
              onChange={(event) => onToggleBranch(branchIds, event.target.checked)}
              className="min-w-0 flex-1 [&_span]:truncate [&_span]:text-text-muted"
            />
          ) : (
            <span className="truncate text-body-sm text-text-muted">{node.topic.title}</span>
          )}
          <div className="flex shrink-0 items-center gap-xs">
            {bank > 0 ? (
              <span className="font-mono text-label-sm text-text-subtle">{bank}</span>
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
              bankCountByTopicId={bankCountByTopicId}
            />
          ))
        : null}
    </div>
  );
}

export function QuizTopicScopePicker({
  topics,
  selectedIds,
  onSelectedIdsChange,
  masteryByTopicId,
  bankCountByTopicId,
  className,
  ...props
}: QuizTopicScopePickerProps) {
  const [search, setSearch] = useState("");
  const [expanded, setExpanded] = useState<Set<string>>(() => new Set());
  const [showExcluded, setShowExcluded] = useState(false);

  const query = search.trim().toLowerCase();
  const selected = useMemo(() => new Set(selectedIds), [selectedIds]);

  const { studyForest, excluded } = useMemo(() => {
    const studyable = topics.filter(isStudyable);
    const excludedTopics = topics.filter((topic) => !isStudyable(topic));
    return {
      studyForest: buildForest(studyable),
      excluded: excludedTopics,
    };
  }, [topics]);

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

  const studyableFlat = useMemo(() => topics.filter(isStudyable), [topics]);

  return (
    <div className={cn("flex flex-col gap-sm", className)} data-testid={props["data-testid"]}>
      <Input
        label="Search topics"
        value={search}
        onChange={(event) => setSearch(event.target.value)}
        placeholder="Find a chapter or section"
      />
      <div className="flex flex-wrap items-center justify-between gap-xs">
        <p className="text-label-sm text-text-muted">
          {selectedIds.length
            ? `${selectedIds.length} topic${selectedIds.length === 1 ? "" : "s"} selected`
            : "Whole subject when none selected"}
        </p>
        <div className="flex flex-wrap gap-xs">
          <Button
            type="button"
            variant="quiet"
            size="sm"
            onClick={() =>
              onSelectedIdsChange(studyableFlat.map((topic) => topic.id))
            }
          >
            Select all
          </Button>
          <Button type="button" variant="quiet" size="sm" onClick={() => onSelectedIdsChange([])}>
            Clear
          </Button>
        </div>
      </div>
      <div className="max-h-64 overflow-y-auto rounded-md border border-border bg-surface p-sm">
        {studyForest.length === 0 ? (
          <p className="text-body-sm text-text-muted">No topics for this material yet.</p>
        ) : (
          studyForest.map((node) => (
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
              bankCountByTopicId={bankCountByTopicId}
            />
          ))
        )}
      </div>
      {excluded.length > 0 ? (
        <div className="flex flex-col gap-xs">
          <Button
            type="button"
            variant="quiet"
            size="sm"
            className="self-start"
            onClick={() => setShowExcluded((value) => !value)}
          >
            <Icon name={showExcluded ? "expand_more" : "chevron_right"} size="sm" />
            Not part of study ({excluded.length})
          </Button>
          {showExcluded ? (
            <ul className="list-none rounded-md border border-border bg-muted/30 p-sm">
              {excluded.map((topic) => (
                <li key={topic.id} className="truncate text-body-sm text-text-muted">
                  {topic.title}
                </li>
              ))}
            </ul>
          ) : null}
        </div>
      ) : null}
    </div>
  );
}