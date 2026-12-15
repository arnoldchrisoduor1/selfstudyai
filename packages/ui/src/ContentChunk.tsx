import { Fragment, type ReactNode } from "react";
import katex from "katex";

import { cn } from "./cn";

export interface ContentChunkProps {
  markdown: string;
  header?: ReactNode;
  footer?: ReactNode;
  /** "lg" is the comfortable reading size; "md" suits chat bubbles and dense panels. */
  size?: "md" | "lg";
  className?: string;
  "data-testid"?: string;
}

type Block =
  | { kind: "code"; text: string }
  | { kind: "math"; tex: string }
  | { kind: "heading"; level: 1 | 2 | 3; text: string }
  | { kind: "list"; ordered: boolean; items: string[] }
  | { kind: "quote"; text: string }
  | { kind: "rule" }
  | { kind: "paragraph"; text: string };

function renderMath(tex: string, display: boolean): string {
  return katex.renderToString(tex, {
    throwOnError: false,
    trust: false,
    displayMode: display,
    strict: "ignore",
    output: "html",
  });
}

/** Splits fenced code and display math out first so their contents are never parsed as markdown. */
function splitLiteralBlocks(source: string): Array<{ literal: Block } | { text: string }> {
  const parts: Array<{ literal: Block } | { text: string }> = [];
  const pattern = /```[^\n]*\n?([\s\S]*?)```|\$\$([\s\S]+?)\$\$/g;
  let cursor = 0;
  for (const match of source.matchAll(pattern)) {
    const index = match.index ?? 0;
    if (index > cursor) parts.push({ text: source.slice(cursor, index) });
    if (match[1] != null) parts.push({ literal: { kind: "code", text: match[1] } });
    else parts.push({ literal: { kind: "math", tex: match[2] ?? "" } });
    cursor = index + match[0].length;
  }
  if (cursor < source.length) parts.push({ text: source.slice(cursor) });
  return parts;
}

const LIST_ITEM = /^\s*(?:([-*+])|(\d+)[.)])\s+(.*)$/;

function parseMarkdown(text: string): Block[] {
  const blocks: Block[] = [];
  const lines = text.replace(/\r\n/g, "\n").split("\n");
  let paragraph: string[] = [];

  const flushParagraph = () => {
    if (paragraph.length) blocks.push({ kind: "paragraph", text: paragraph.join("\n") });
    paragraph = [];
  };

  for (let index = 0; index < lines.length; index += 1) {
    const line = lines[index] ?? "";
    if (!line.trim()) {
      flushParagraph();
      continue;
    }
    const heading = /^(#{1,6})\s+(.+?)\s*#*$/.exec(line);
    if (heading) {
      flushParagraph();
      const level = Math.min((heading[1] ?? "#").length, 3) as 1 | 2 | 3;
      blocks.push({ kind: "heading", level, text: heading[2] ?? "" });
      continue;
    }
    if (/^\s*([-*_])(\s*\1){2,}\s*$/.test(line)) {
      flushParagraph();
      blocks.push({ kind: "rule" });
      continue;
    }
    if (/^\s*>/.test(line)) {
      flushParagraph();
      const quoted: string[] = [];
      while (index < lines.length && /^\s*>/.test(lines[index] ?? "")) {
        quoted.push((lines[index] ?? "").replace(/^\s*>\s?/, ""));
        index += 1;
      }
      index -= 1;
      blocks.push({ kind: "quote", text: quoted.join("\n") });
      continue;
    }
    const item = LIST_ITEM.exec(line);
    if (item) {
      flushParagraph();
      const ordered = item[2] != null;
      const items: string[] = [];
      while (index < lines.length) {
        const next = LIST_ITEM.exec(lines[index] ?? "");
        if (!next || (next[2] != null) !== ordered) break;
        items.push(next[3] ?? "");
        index += 1;
      }
      index -= 1;
      blocks.push({ kind: "list", ordered, items });
      continue;
    }
    paragraph.push(line.trimEnd());
  }
  flushParagraph();
  return blocks;
}

function blocksFrom(source: string): Block[] {
  return splitLiteralBlocks(source).flatMap((part) => ("literal" in part ? [part.literal] : parseMarkdown(part.text)));
}

const INLINE =
  /\*\*([^*]+)\*\*|\*([^*\s][^*]*?)\*|`([^`]+)`|\$(?!\s)([^$\n]*[^$\s\n])\$(?!\d)|\[([^\]]+)\]\((https?:\/\/[^)\s]+)\)/g;

function inlineNodes(text: string, keyPrefix: string): ReactNode[] {
  const nodes: ReactNode[] = [];
  let cursor = 0;
  let index = 0;
  for (const match of text.matchAll(INLINE)) {
    const at = match.index ?? 0;
    if (at > cursor) nodes.push(<Fragment key={`${keyPrefix}-t-${index}`}>{text.slice(cursor, at)}</Fragment>);
    index += 1;
    const key = `${keyPrefix}-i-${index}`;
    if (match[1] != null) {
      nodes.push(
        <strong key={key} className="font-semibold text-foreground">
          {inlineNodes(match[1], key)}
        </strong>,
      );
    } else if (match[2] != null) {
      nodes.push(<em key={key}>{inlineNodes(match[2], key)}</em>);
    } else if (match[3] != null) {
      nodes.push(
        <code key={key} className="rounded-sm bg-muted px-xs py-px font-mono text-[0.9em] text-foreground">
          {match[3]}
        </code>,
      );
    } else if (match[4] != null) {
      nodes.push(
        <span
          key={key}
          className="inline-block max-w-full align-middle"
          dangerouslySetInnerHTML={{ __html: renderMath(match[4], false) }}
        />,
      );
    } else if (match[5] != null && match[6] != null) {
      nodes.push(
        <a
          key={key}
          href={match[6]}
          target="_blank"
          rel="noopener noreferrer"
          className="font-medium text-primary underline underline-offset-2 hover:text-primary-hover"
        >
          {match[5]}
        </a>,
      );
    }
    cursor = at + match[0].length;
  }
  if (cursor < text.length) nodes.push(<Fragment key={`${keyPrefix}-t-end`}>{text.slice(cursor)}</Fragment>);
  return nodes;
}

/** Renders bold, italics, code, links and inline math without any block wrapper. */
export function InlineMarkdown({ text }: { text: string }) {
  return <>{inlineNodes(text, "inline")}</>;
}

const headingClass: Record<1 | 2 | 3, string> = {
  1: "text-headline-sm font-bold text-foreground",
  2: "text-body-lg font-bold text-foreground",
  3: "text-body-md font-bold uppercase tracking-wide text-text-muted",
};

export function ContentChunk({ markdown, header, footer, size = "lg", className, ...props }: ContentChunkProps) {
  const blocks = blocksFrom(markdown);
  return (
    <article
      data-testid={props["data-testid"] ?? "content-chunk"}
      className={cn("flex flex-col gap-md motion-safe:animate-[reveal-up_var(--motion-slow)_ease-out]", className)}
    >
      {header}
      <div
        className={cn(
          "flex flex-col text-foreground [overflow-wrap:anywhere]",
          size === "lg" ? "gap-md text-body-lg" : "gap-sm text-body-md",
        )}
      >
        {blocks.map((block, index) => {
          const key = `b-${index}`;
          switch (block.kind) {
            case "code":
              return (
                <pre
                  key={key}
                  className="overflow-x-auto rounded-md border border-border bg-surface-dim p-md font-mono text-body-sm text-foreground"
                >
                  <code>{block.text.replace(/\n$/, "")}</code>
                </pre>
              );
            case "math":
              return (
                <span
                  key={key}
                  className="block max-w-full overflow-x-auto py-xs text-foreground"
                  dangerouslySetInnerHTML={{ __html: renderMath(block.tex, true) }}
                />
              );
            case "heading": {
              const Tag = block.level === 1 ? "h3" : "h4";
              return (
                <Tag key={key} className={cn("mt-sm first:mt-0", headingClass[block.level])}>
                  {inlineNodes(block.text, key)}
                </Tag>
              );
            }
            case "list": {
              const List = block.ordered ? "ol" : "ul";
              return (
                <List
                  key={key}
                  className={cn(
                    "flex flex-col gap-xs pl-lg marker:font-semibold marker:text-primary",
                    block.ordered ? "list-decimal" : "list-disc",
                  )}
                >
                  {block.items.map((item, itemIndex) => (
                    <li key={`${key}-${itemIndex}`} className="pl-xs">
                      {inlineNodes(item, `${key}-${itemIndex}`)}
                    </li>
                  ))}
                </List>
              );
            }
            case "quote":
              return (
                <blockquote
                  key={key}
                  className="whitespace-pre-line rounded-r-md border-l-4 border-primary-border bg-primary-subtle py-sm pl-md pr-sm text-text-muted"
                >
                  {inlineNodes(block.text, key)}
                </blockquote>
              );
            case "rule":
              return <hr key={key} className="border-border" />;
            default:
              return (
                <p key={key} className="whitespace-pre-line leading-relaxed">
                  {inlineNodes(block.text, key)}
                </p>
              );
          }
        })}
      </div>
      {footer}
    </article>
  );
}
