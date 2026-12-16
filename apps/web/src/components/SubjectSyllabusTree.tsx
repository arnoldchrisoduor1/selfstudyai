import { useMemo, useState } from "react";

import { Badge } from "@self-study/ui/Badge";
import { Button } from "@self-study/ui/Button";
import { Icon } from "@self-study/ui/Icon";
import { SearchInput } from "@self-study/ui/SearchInput";

import type { SyllabusModule, Topic } from "@/lib/api-client";

export interface SubjectSyllabusTreeProps {
  studyModules: SyllabusModule[];
  excludedTopics: Topic[];
  bankCountByTopicId: Map<string, number>;
  onLearn: (topicId: string) => void;
  onQuiz: (topicId: string) => void;
  learnBusyId?: string | null;
  className?: string;
}

interface ModuleNode {
  module: SyllabusModule;
  children: ModuleNode[];
}

function buildModuleTree(rows: SyllabusModule[]): ModuleNode[] {
  const nodes = new Map<string, ModuleNode>();
  for (const entry of rows) {
    nodes.set(entry.id, { module: entry, children: [] });
  }
  const roots: ModuleNode[] = [];
  for (const node of nodes.values()) {
    const parentId = node.module.parent_id;
    const parent = parentId ? nodes.get(parentId) : undefined;
    if (parent) parent.children.push(node);
    else roots.push(node);
  }
  const sortNodes = (list: ModuleNode[]) => {
    list.sort(
      (a, b) => a.module.position - b.module.position || a.module.title.localeCompare(b.module.title),
    );
    list.forEach((row) => sortNodes(row.children));
  };
  sortNodes(roots);
  return roots;
}

function statusLabel(status: string): string {
  if (status === "strong") return "Mastered";
  if (status === "stable") return "Learning";
  if (status === "review") return "Needs review";
  return "Not started";
}

function statusTone(status: string): "strong" | "stable" | "review" | "neutral" | "weak" {
  if (status === "strong") return "strong";
  if (status === "stable") return "stable";
  if (status === "review") return "review";
  return "neutral";
}

function matchesModule(node: ModuleNode, query: string): boolean {
  if (!query) return true;
  const hay = node.module.title.toLowerCase();
  if (hay.includes(query)) return true;
  return node.children.some((child) => matchesModule(child, query));
}

function ModuleRow({
  node,
  depth,
  query,
  expanded,
  onExpandToggle,
  bankCountByTopicId,
  onLearn,
  onQuiz,
  learnBusyId,
}: {
  node: ModuleNode;
  depth: number;
  query: string;
  expanded: Set<string>;
  onExpandToggle: (id: string) => void;
  bankCountByTopicId: Map<string, number>;
  onLearn: (topicId: string) => void;
  onQuiz: (topicId: string) => void;
  learnBusyId?: string | null;
}) {
  if (!matchesModule(node, query)) return null;
  const hasChildren = node.children.length > 0;
  const open = expanded.has(node.module.id) || Boolean(query);
  const bank = bankCountByTopicId.get(node.module.id) ?? node.module.card_count;

  return (
    <div className="flex flex-col gap-xs">
      <div
        className="flex min-h-11 flex-wrap items-center gap-sm rounded-md border border-border bg-surface px-sm py-xs"
        style={{ marginLeft: depth * 12 }}
      >
        {hasChildren ? (
          <Button
            type="button"
            variant="quiet"
            size="sm"
            className="h-9 w-9 shrink-0 p-0"
            aria-expanded={open}
            aria-label={open ? "Collapse section" : "Expand section"}
            onClick={() => onExpandToggle(node.module.id)}
          >
            <Icon name={open ? "expand_more" : "chevron_right"} size="sm" />
          </Button>
        ) : (
          <span className="inline-block h-9 w-9 shrink-0" aria-hidden />
        )}
        <span className="min-w-0 flex-1 truncate text-body-sm font-medium text-foreground">{node.module.title}</span>
        <Badge label={statusLabel(node.module.status)} tone={statusTone(node.module.status)} className="shrink-0 rounded-md" />
        {bank > 0 ? (
          <span className="shrink-0 text-label-sm text-text-muted">{bank} questions</span>
        ) : null}
        {node.module.mastery_pct > 0 ? (
          <span className="shrink-0 text-label-sm font-semibold text-text-muted">{node.module.mastery_pct}%</span>
        ) : null}
        <p className="flex w-full basis-full flex-wrap gap-xs sm:ml-auto sm:w-auto sm:basis-auto">
          <Button
            variant="secondary"
            size="sm"
            disabled={learnBusyId === node.module.id}
            onClick={() => onLearn(node.module.id)}
          >
            Learn
          </Button>
          <Button variant="quiet" size="sm" onClick={() => onQuiz(node.module.id)}>
            Quiz
          </Button>
        </p>
      </div>
      {hasChildren && open
        ? node.children.map((child) => (
            <ModuleRow
              key={child.module.id}
              node={child}
              depth={depth + 1}
              query={query}
              expanded={expanded}
              onExpandToggle={onExpandToggle}
              bankCountByTopicId={bankCountByTopicId}
              onLearn={onLearn}
              onQuiz={onQuiz}
              learnBusyId={learnBusyId}
            />
          ))
        : null}
    </div>
  );
}

export function SubjectSyllabusTree({
  studyModules,
  excludedTopics,
  bankCountByTopicId,
  onLearn,
  onQuiz,
  learnBusyId,
  className,
}: SubjectSyllabusTreeProps) {
  const [query, setQuery] = useState("");
  const [expanded, setExpanded] = useState<Set<string>>(() => new Set());
  const [excludedOpen, setExcludedOpen] = useState(false);
  const needle = query.trim().toLowerCase();

  const forest = useMemo(() => buildModuleTree(studyModules), [studyModules]);

  const filteredExcluded = useMemo(() => {
    if (!needle) return excludedTopics;
    return excludedTopics.filter((topic) => topic.title.toLowerCase().includes(needle));
  }, [excludedTopics, needle]);

  function onExpandToggle(id: string) {
    setExpanded((current) => {
      const next = new Set(current);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  }

  return (
    <div className={`flex flex-col gap-md ${className ?? ""}`} data-testid="subject-syllabus">
      <SearchInput
        label="Search syllabus"
        labelHidden
        value={query}
        placeholder="Search topics…"
        onChange={(event) => setQuery(event.target.value)}
      />
      {forest.length === 0 ? (
        <p className="text-body-sm text-text-muted">No study topics yet. Upload materials to build a syllabus.</p>
      ) : (
        <div className="flex flex-col gap-xs">
          {forest.map((node) => (
            <ModuleRow
              key={node.module.id}
              node={node}
              depth={0}
              query={needle}
              expanded={expanded}
              onExpandToggle={onExpandToggle}
              bankCountByTopicId={bankCountByTopicId}
              onLearn={onLearn}
              onQuiz={onQuiz}
              learnBusyId={learnBusyId}
            />
          ))}
        </div>
      )}
      {excludedTopics.length > 0 ? (
        <div className="border-t border-border pt-md">
          <Button
            variant="quiet"
            className="w-full justify-between"
            aria-expanded={excludedOpen}
            onClick={() => setExcludedOpen((open) => !open)}
          >
            Not part of study ({excludedTopics.length})
            <Icon name={excludedOpen ? "expand_less" : "expand_more"} size="sm" />
          </Button>
          {excludedOpen ? (
            <ul className="mt-sm flex flex-col gap-xs rounded-md border border-border bg-surface-dim p-sm">
              {filteredExcluded.length === 0 ? (
                <li className="text-body-sm text-text-muted">No matches.</li>
              ) : (
                filteredExcluded.map((topic) => (
                  <li key={topic.id} className="truncate text-body-sm text-text-muted">
                    {topic.title}
                  </li>
                ))
              )}
            </ul>
          ) : null}
        </div>
      ) : null}
    </div>
  );
}