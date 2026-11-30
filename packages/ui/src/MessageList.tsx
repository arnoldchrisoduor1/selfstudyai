import { Button } from "./Button";
import { cn } from "./cn";
import { ContentChunk } from "./ContentChunk";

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
  className?: string;
  "data-testid"?: string;
}

const roleLabel: Record<MessageRole, string> = {
  user: "You",
  assistant: "Tutor",
  system: "Note",
};

export function MessageList({ messages, onRetry, className, ...props }: MessageListProps) {
  return (
    <ol
      aria-live="polite"
      data-testid={props["data-testid"] ?? "message-list"}
      className={cn("flex max-h-96 flex-col gap-md overflow-y-auto", className)}
    >
      {messages.map((message) => {
        const status = message.status ?? "complete";
        return (
          <li
            key={message.id}
            className={cn(
              "flex flex-col gap-xs rounded-md border border-border p-md",
              message.role === "user" && "bg-surface",
              message.role === "assistant" && "bg-card",
              message.role === "system" && "bg-muted",
            )}
          >
            <span className="text-label-sm text-text-muted">{roleLabel[message.role]}</span>
            {message.role === "user" ? (
              <p className="whitespace-pre-wrap text-body-md text-foreground">{message.content}</p>
            ) : (
              <ContentChunk markdown={message.content} data-testid={`message-${message.id}`} />
            )}
            {status === "streaming" ? (
              <span className="text-label-sm text-text-muted">
                Streaming
                <span aria-hidden="true" className="ml-xs inline-block motion-safe:animate-pulse motion-reduce:animate-none">
                  |
                </span>
              </span>
            ) : null}
            {status === "failed" ? (
              <div className="flex flex-wrap items-center gap-sm">
                <span className="text-body-sm text-status-weak">Message failed.</span>
                {onRetry ? (
                  <Button variant="secondary" onClick={() => onRetry(message.id)} data-testid={`retry-${message.id}`}>
                    Retry
                  </Button>
                ) : null}
              </div>
            ) : null}
          </li>
        );
      })}
    </ol>
  );
}
