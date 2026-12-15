import { useEffect, useRef } from "react";
import { AnimatePresence, motion } from "framer-motion";

import { Button } from "./Button";
import { ContentChunk } from "./ContentChunk";
import { Icon } from "./Icon";
import { cn } from "./cn";
import { motionBase } from "./motion";

export type MessageRole = "user" | "assistant" | "system";
export type MessageStatus = "complete" | "streaming" | "failed";

export interface MessageListItem {
  id: string;
  role: MessageRole;
  content: string;
  status?: MessageStatus;
}

export interface MessageListProps {
  messages: MessageListItem[];
  onRetry?: (id: string) => void;
  /** Shown when there are no messages yet. */
  emptyHint?: string;
  className?: string;
  "data-testid"?: string;
}

const roleLabel: Record<MessageRole, string> = {
  user: "You",
  assistant: "Tutor",
  system: "Note",
};

function TypingDots() {
  return (
    <span className="inline-flex items-center gap-xs py-xs" role="status" aria-label="The tutor is typing">
      {[0, 1, 2].map((dot) => (
        <motion.span
          key={dot}
          className="h-2 w-2 rounded-full bg-text-subtle"
          animate={{ y: [0, -4, 0], opacity: [0.5, 1, 0.5] }}
          transition={{ duration: 0.9, repeat: Infinity, delay: dot * 0.15, ease: "easeInOut" }}
        />
      ))}
    </span>
  );
}

export function MessageList({ messages, onRetry, emptyHint, className, ...props }: MessageListProps) {
  const listRef = useRef<HTMLOListElement>(null);
  const last = messages[messages.length - 1];

  useEffect(() => {
    const list = listRef.current;
    if (list) list.scrollTo({ top: list.scrollHeight, behavior: "smooth" });
  }, [messages.length, last?.content]);

  return (
    <ol
      ref={listRef}
      aria-live="polite"
      data-testid={props["data-testid"] ?? "message-list"}
      className={cn("flex max-h-[32rem] flex-col gap-md overflow-y-auto pr-xs", className)}
    >
      {messages.length === 0 && emptyHint ? (
        <li className="rounded-md border border-dashed border-border px-md py-sm text-body-md text-text-muted">
          {emptyHint}
        </li>
      ) : null}
      <AnimatePresence initial={false}>
        {messages.map((message) => {
          const status = message.status ?? "complete";
          const mine = message.role === "user";
          const waiting = status === "streaming" && message.content.length === 0;
          return (
            <motion.li
              key={message.id}
              layout="position"
              initial={{ opacity: 0, y: 10 }}
              animate={{ opacity: 1, y: 0 }}
              transition={motionBase}
              className={cn("flex items-end gap-sm", mine && "flex-row-reverse")}
            >
              <span
                aria-hidden="true"
                className={cn(
                  "inline-flex h-8 w-8 shrink-0 items-center justify-center rounded-full",
                  mine ? "bg-primary-subtle text-primary" : "bg-primary text-primary-foreground",
                )}
              >
                <Icon name={mine ? "person" : message.role === "system" ? "info" : "school"} size="sm" />
              </span>
              <div
                className={cn(
                  "flex min-w-0 max-w-[85%] flex-col gap-xs rounded-card border px-md py-sm",
                  mine
                    ? "rounded-br-sm border-primary-border bg-primary-subtle"
                    : "rounded-bl-sm border-border bg-surface-dim",
                  message.role === "system" && "bg-muted",
                  status === "failed" && "border-status-weak-border bg-status-weak-bg",
                )}
              >
                <span className="sr-only">{roleLabel[message.role]}</span>
                {waiting ? (
                  <TypingDots />
                ) : mine ? (
                  <p className="whitespace-pre-wrap text-body-md text-foreground">{message.content}</p>
                ) : (
                  <ContentChunk
                    markdown={message.content}
                    size="md"
                    className="motion-safe:animate-none"
                    data-testid={`message-${message.id}`}
                  />
                )}
                {status === "streaming" && !waiting ? (
                  <span aria-hidden="true" className="text-label-sm text-text-muted motion-safe:animate-pulse">
                    Writing…
                  </span>
                ) : null}
                {status === "failed" ? (
                  <div className="flex flex-wrap items-center gap-sm">
                    <span className="text-body-sm font-medium text-status-weak">Message failed.</span>
                    {onRetry ? (
                      <Button variant="secondary" size="sm" onClick={() => onRetry(message.id)} data-testid={`retry-${message.id}`}>
                        Retry
                      </Button>
                    ) : null}
                  </div>
                ) : null}
              </div>
            </motion.li>
          );
        })}
      </AnimatePresence>
    </ol>
  );
}
