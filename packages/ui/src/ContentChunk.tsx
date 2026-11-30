import { Fragment, type ReactNode } from "react";
import katex from "katex";

import { cn } from "./cn";

export interface ContentChunkProps {
  markdown: string;
  header?: ReactNode;
  footer?: ReactNode;
  className?: string;
  "data-testid"?: string;
}

type Block =
  | { kind: "code"; text: string }
  | { kind: "math"; tex: string; display: boolean }
  | { kind: "text"; text: string };

function renderMath(tex: string, display: boolean): string {
  return katex.renderToString(tex, {
    throwOnError: false,
    trust: false,
    displayMode: display,
    strict: "ignore",
    output: "html",
  });
}

function blocksFrom(source: string): Block[] {
  const blocks: Block[] = [];
  const fence = /```[^\n]*\n?([\s\S]*?)```/g;
  let cursor = 0;
  for (const match of source.matchAll(fence)) {
    const index = match.index ?? 0;
    if (index > cursor) blocks.push(...mathBlocks(source.slice(cursor, index)));
    blocks.push({ kind: "code", text: match[1] ?? "" });
    cursor = index + match[0].length;
  }
  if (cursor < source.length) blocks.push(...mathBlocks(source.slice(cursor)));
  return blocks;
}

function mathBlocks(source: string): Block[] {
  const blocks: Block[] = [];
  const pattern = /\$\$([\s\S]+?)\$\$|\$([^$\n]+?)\$/g;
  let cursor = 0;
  for (const match of source.matchAll(pattern)) {
    const index = match.index ?? 0;
    if (index > cursor) blocks.push({ kind: "text", text: source.slice(cursor, index) });
    if (match[1] != null) blocks.push({ kind: "math", tex: match[1], display: true });
    else blocks.push({ kind: "math", tex: match[2] ?? "", display: false });
    cursor = index + match[0].length;
  }
  if (cursor < source.length) blocks.push({ kind: "text", text: source.slice(cursor) });
  return blocks;
}

function inlineNodes(text: string, keyPrefix: string): ReactNode[] {
  const nodes: ReactNode[] = [];
  const pattern = /\*\*([^*]+)\*\*|`([^`]+)`/g;
  let cursor = 0;
  let index = 0;
  for (const match of text.matchAll(pattern)) {
    const at = match.index ?? 0;
    if (at > cursor) nodes.push(<Fragment key={`${keyPrefix}-t-${index}`}>{text.slice(cursor, at)}</Fragment>);
    index += 1;
    if (match[1] != null) {
      nodes.push(
        <strong key={`${keyPrefix}-b-${index}`} className="font-semibold">
          {match[1]}
        </strong>,
      );
    } else {
      nodes.push(
        <code key={`${keyPrefix}-c-${index}`} className="rounded-sm bg-muted px-xs font-mono text-body-sm">
          {match[2]}
        </code>,
      );
    }
    cursor = at + match[0].length;
  }
  if (cursor < text.length) nodes.push(<Fragment key={`${keyPrefix}-t-end`}>{text.slice(cursor)}</Fragment>);
  return nodes;
}

export function ContentChunk({ markdown, header, footer, className, ...props }: ContentChunkProps) {
  const blocks = blocksFrom(markdown);
  return (
    <article
      data-testid={props["data-testid"] ?? "content-chunk"}
      className={cn(
        "flex flex-col gap-md motion-safe:animate-[reveal-up_var(--motion-slow)_ease-out]",
        className,
      )}
    >
      {header}
      <div className="flex flex-col gap-sm text-body-md text-foreground">
        {blocks.map((block, index) => {
          if (block.kind === "code") {
            return (
              <pre
                key={`code-${index}`}
                className="overflow-x-auto rounded-md bg-muted p-md font-mono text-body-sm text-foreground"
              >
                <code>{block.text.replace(/\n$/, "")}</code>
              </pre>
            );
          }
          if (block.kind === "math") {
            return (
              <span
                key={`math-${index}`}
                className={cn("max-w-full overflow-x-auto text-foreground", block.display && "block")}
                dangerouslySetInnerHTML={{ __html: renderMath(block.tex, block.display) }}
              />
            );
          }
          const paragraphs = block.text.split(/\n{2,}/);
          return (
            <Fragment key={`text-${index}`}>
              {paragraphs.map((paragraph, paragraphIndex) => (
                <p key={`p-${index}-${paragraphIndex}`} className="whitespace-pre-wrap">
                  {inlineNodes(paragraph, `${index}-${paragraphIndex}`)}
                </p>
              ))}
            </Fragment>
          );
        })}
      </div>
      {footer}
    </article>
  );
}
